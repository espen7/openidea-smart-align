// Copyright 2026 espen7
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Core vertical code alignment engine.
//!
//! Adapted for OpenIDEA's UTF-16 editor coordinates, document-wide multiline
//! lexical state tracking, structural bracket/generic depth awareness,
//! same-type column alignment, East Asian display width calculation, and
//! multi-selection [`TextEdit`] generation.

pub mod align_info;
pub mod lexer;
pub mod line;
pub mod token;

use std::collections::HashSet;

use openidea_plugin::{Position, Range, TextEdit};

use align_info::AlignConfig;
use lexer::{LexState, Lexer};
use line::Line;
use token::TokenType;

/// Computes non-overlapping, minimal [`TextEdit`]s for the current editor
/// `selections`.
///
/// Lexical state for multiline string literals (`` `...` ``, `"""..."""`,
/// `'''...'''`) and multiline block comments (`/* ... */`), as well as bracket
/// nesting depth, is tracked from the beginning of `text` so that:
/// - continuation lines inside literals/comments are never mistaken for code,
///   even when a selection starts mid-literal;
/// - nested commas inside generics (`<...>`) or brackets (`(...)`, `[...]`)
///   are skipped when outer assignments/colons/fat-arrows are present.
///
/// - Each **empty selection (cursor)** triggers automatic block detection
///   around `selection.start.line` to find contiguous lines at the same
///   structural scope sharing common alignable delimiters.
/// - Each **non-empty selection** aligns the selected line span directly,
///   excluding the trailing line if `selection.end.character == 0` and
///   `selection.end.line > selection.start.line`.
/// - Overlapping or duplicate line ranges produced by multiple cursors are
///   merged before computing edits, ensuring strictly non-overlapping edits
///   for [`openidea_plugin::TextEditor::apply_edits`].
pub fn compute_block_edits(text: &str, selections: &[Range]) -> Vec<TextEdit> {
    let (raw_lines, line_sep) = split_lines_with_sep(text);
    if raw_lines.is_empty() {
        return Vec::new();
    }

    let lexer = Lexer::default_rules();
    let config = AlignConfig::default_rules();
    let lines = tokenize_document_lines(&raw_lines, &lexer);
    let last_line_idx = raw_lines.len() - 1;

    let mut auto_blocks: Vec<(usize, usize, Option<HashSet<TokenType>>)> = Vec::new();
    let mut manual_blocks: Vec<(usize, usize, Option<HashSet<TokenType>>)> = Vec::new();

    for sel in selections {
        if sel.start == sel.end {
            let anchor = (sel.start.line as usize).min(last_line_idx);
            if let Some((start, end, kinds)) = detect_block_bounds(&lines, anchor, &config) {
                auto_blocks.push((start, end, Some(kinds)));
            }
        } else {
            let start = (sel.start.line as usize).min(last_line_idx);
            let mut end = (sel.end.line as usize).min(last_line_idx);
            if sel.end.character == 0 && end > start {
                end -= 1;
            }
            manual_blocks.push((start, end, None));
        }
    }

    let mut all_blocks = auto_blocks;
    all_blocks.extend(manual_blocks);
    let merged = merge_blocks(all_blocks);
    let mut edits = Vec::new();

    for (start, end, allowed_kinds) in merged {
        let aligned_lines = align_block(lines[start..=end].to_vec(), allowed_kinds, &config);
        let original = raw_lines[start..=end].join(line_sep);
        let formatted = aligned_lines.join(line_sep);
        if formatted != original {
            let end_col_utf16 = raw_lines[end].encode_utf16().count() as u32;
            edits.push(TextEdit {
                range: Range::new(
                    Position::new(start as u32, 0),
                    Position::new(end as u32, end_col_utf16),
                ),
                text: formatted,
            });
        }
    }

    edits
}

/// Aligns the contiguous block surrounding `anchor` line and returns the full
/// updated document string.
///
/// Primarily useful for standalone testing and verification.
pub fn align_around_cursor(text: &str, anchor: usize) -> String {
    let (raw_lines, line_sep) = split_lines_with_sep(text);
    if raw_lines.is_empty() || anchor >= raw_lines.len() {
        return text.to_owned();
    }

    let lexer = Lexer::default_rules();
    let config = AlignConfig::default_rules();
    let lines = tokenize_document_lines(&raw_lines, &lexer);
    let Some((start, end, kinds)) = detect_block_bounds(&lines, anchor, &config) else {
        return text.to_owned();
    };

    replace_range_in_text(&raw_lines, &lines, start, end, Some(kinds), line_sep, &config)
}

/// Aligns the inclusive line range `start..=end` and returns the full updated
/// document string.
pub fn align_range(text: &str, start: usize, end: usize) -> String {
    let (raw_lines, line_sep) = split_lines_with_sep(text);
    if raw_lines.is_empty() || start > end || end >= raw_lines.len() {
        return text.to_owned();
    }

    let lexer = Lexer::default_rules();
    let config = AlignConfig::default_rules();
    let lines = tokenize_document_lines(&raw_lines, &lexer);
    replace_range_in_text(&raw_lines, &lines, start, end, None, line_sep, &config)
}

fn tokenize_document_lines(raw_lines: &[&str], lexer: &Lexer) -> Vec<Line> {
    let mut lines = Vec::with_capacity(raw_lines.len());
    let mut lex_state = LexState::Normal;
    let mut bracket_depth = 0usize;

    for raw in raw_lines {
        let (tokens, next_state) = lexer.tokenize_with_state(raw, lex_state);
        let (line, next_depth) = Line::from_tokens_with_depth(tokens, bracket_depth);
        lines.push(line);
        lex_state = next_state;
        bracket_depth = next_depth;
    }

    lines
}

fn replace_range_in_text(
    raw_lines: &[&str],
    lines: &[Line],
    start: usize,
    end: usize,
    allowed_kinds: Option<HashSet<TokenType>>,
    line_sep: &str,
    config: &AlignConfig,
) -> String {
    let formatted = align_block(lines[start..=end].to_vec(), allowed_kinds, config);

    let mut out = Vec::with_capacity(raw_lines.len());
    out.extend(raw_lines[..start].iter().map(|s| (*s).to_owned()));
    out.extend(formatted);
    out.extend(raw_lines[end + 1..].iter().map(|s| (*s).to_owned()));
    out.join(line_sep)
}

fn detect_block_bounds(
    lines: &[Line],
    anchor: usize,
    config: &AlignConfig,
) -> Option<(usize, usize, HashSet<TokenType>)> {
    let (mut common_tokens, anchor_depth, anchor_has_primary) = lines[anchor].structural_profile(config);
    if common_tokens.is_empty() {
        return None;
    }

    let mut start = anchor;
    for i in (0..anchor).rev() {
        let (line_tokens, line_depth, line_has_primary) = lines[i].structural_profile(config);
        if line_has_primary != anchor_has_primary || line_depth != anchor_depth {
            break;
        }
        let shared: HashSet<TokenType> = common_tokens.intersection(&line_tokens).copied().collect();
        if shared.is_empty() {
            break;
        }
        common_tokens = shared;
        start = i;
    }

    let mut end = anchor;
    for (i, line) in lines.iter().enumerate().skip(anchor + 1) {
        let (line_tokens, line_depth, line_has_primary) = line.structural_profile(config);
        if line_has_primary != anchor_has_primary || line_depth != anchor_depth {
            break;
        }
        let shared: HashSet<TokenType> = common_tokens.intersection(&line_tokens).copied().collect();
        if shared.is_empty() {
            break;
        }
        common_tokens = shared;
        end = i;
    }

    Some((start, end, common_tokens))
}

fn align_block(
    mut lines: Vec<Line>,
    allowed_code_kinds: Option<HashSet<TokenType>>,
    config: &AlignConfig,
) -> Vec<String> {
    let count = lines.len();
    let effective_allowed: HashSet<TokenType> = match allowed_code_kinds {
        Some(kinds) => kinds,
        None => {
            let mut common: Option<HashSet<TokenType>> = None;
            for line in &lines {
                let (kinds, _, _) = line.structural_profile(config);
                if kinds.is_empty() {
                    continue;
                }
                common = Some(match common {
                    None => kinds,
                    Some(prev) => prev.intersection(&kinds).copied().collect(),
                });
            }
            match common {
                Some(c) if !c.is_empty() => c,
                _ => config.code_token_types().into_iter().collect(),
            }
        }
    };

    for line in &mut lines {
        line.mark_alignable(&effective_allowed, config);
    }

    let ignorable: Vec<bool> = lines.iter().map(|line| !line.has_alignable_code()).collect();

    for (i, line) in lines.iter_mut().enumerate() {
        if !ignorable[i] {
            line.trim_around_alignable();
        }
    }

    let mut result_lines = vec![String::new(); count];
    let mut next_token_start = vec![0usize; count];
    let mut completed = vec![false; count];

    loop {
        // First flush any active line that has no remaining alignable code tokens
        // (or has reached its trailing end-of-line comment).
        let mut candidate_kinds: Vec<(usize, TokenType)> = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if ignorable[i] || completed[i] {
                continue;
            }
            match line.next_alignable_from(next_token_start[i]) {
                Some(idx) if line.tokens[idx].kind == TokenType::EndOfLineComment => {
                    result_lines[i].push_str(&line.raw_text_between(next_token_start[i], idx));
                    next_token_start[i] = idx;
                    completed[i] = true;
                }
                Some(idx) => {
                    candidate_kinds.push((i, line.tokens[idx].kind));
                }
                None => {
                    result_lines[i]
                        .push_str(&line.raw_text_between(next_token_start[i], line.tokens.len()));
                    next_token_start[i] = line.tokens.len();
                    completed[i] = true;
                }
            }
        }

        let Some(col_kind) = select_column_kind(&candidate_kinds) else {
            break;
        };

        let mut participating = Vec::with_capacity(candidate_kinds.len());
        for &(i, kind) in &candidate_kinds {
            if kind != col_kind {
                continue;
            }
            let line = &lines[i];
            let align_idx = line
                .next_alignable_from(next_token_start[i])
                .expect("candidate index must exist");
            result_lines[i].push_str(&line.raw_text_between(next_token_start[i], align_idx));
            next_token_start[i] = align_idx;
            participating.push(i);
        }

        // Preserve existing behaviour when all non-ignorable lines are homogeneous
        // (e.g. an already-completed line still contributes to furthest column width
        // when another line has extra same-type delimiters), while restricting to
        // participating lines if the block mixes heterogeneous delimiter types.
        let heterogeneous = candidate_kinds.iter().any(|&(_, k)| k != col_kind);
        let furthest_width = if heterogeneous {
            participating
                .iter()
                .map(|&i| display_width(&result_lines[i]))
                .max()
                .unwrap_or(0)
        } else {
            (0..count)
                .filter(|&i| !ignorable[i])
                .map(|i| display_width(&result_lines[i]))
                .max()
                .unwrap_or(0)
        };

        let longest_op_width = participating
            .iter()
            .map(|&i| display_width(&lines[i].tokens[next_token_start[i]].text))
            .max()
            .unwrap_or(0);

        for &i in &participating {
            let line = &lines[i];
            let cur_idx = next_token_start[i];
            let current = &line.tokens[cur_idx];
            let next_tok = line.tokens.get(cur_idx + 1);
            let Some(info) = config.get(current.kind) else {
                continue;
            };

            let padding_num = furthest_width.saturating_sub(display_width(&result_lines[i]));
            let op_right_pad = longest_op_width.saturating_sub(display_width(&current.text));
            let is_last_code_token =
                next_tok.is_none_or(|t| t.kind == TokenType::EndOfLineComment);

            if !is_last_code_token || info.align_last {
                push_spaces(&mut result_lines[i], padding_num + info.left_padding + op_right_pad);
            }
            result_lines[i].push_str(&current.text);

            if is_last_code_token {
                completed[i] = true;
            } else {
                push_spaces(&mut result_lines[i], info.right_padding);
            }

            next_token_start[i] = cur_idx + 1;
        }
    }

    // Align trailing end-of-line comments across all non-ignorable lines.
    let comment_column = result_lines
        .iter()
        .map(|s| display_width(s))
        .max()
        .unwrap_or(0);
    let comment_left_padding = config
        .get(TokenType::EndOfLineComment)
        .map_or(1, |c| c.left_padding);

    for (i, line) in lines.iter().enumerate() {
        if ignorable[i] {
            result_lines[i] = line.raw_text_between(0, line.tokens.len());
            continue;
        }
        let cur_idx = next_token_start[i];
        if let Some(comment) = line.tokens.get(cur_idx) {
            // Compute column padding before adding `comment_left_padding` so the
            // longest code line still receives the leading separator space.
            let padding_num = comment_column.saturating_sub(display_width(&result_lines[i]));
            if cur_idx != 0 {
                push_spaces(&mut result_lines[i], comment_left_padding);
            }
            push_spaces(&mut result_lines[i], padding_num);
            result_lines[i].push_str(&comment.text);
        }
    }

    result_lines
}

fn select_column_kind(candidates: &[(usize, TokenType)]) -> Option<TokenType> {
    if candidates.is_empty() {
        return None;
    }
    let priority = |k: TokenType| match k {
        TokenType::Assign => 0,
        TokenType::FatArrow => 1,
        TokenType::Colon => 2,
        TokenType::Comma => 3,
        _ => 4,
    };
    candidates
        .iter()
        .map(|&(_, k)| k)
        .min_by_key(|&k| priority(k))
}

/// Computes visual column width treating East Asian wide / CJK / emoji
/// characters as 2 columns and combining marks as 0 columns.
pub(crate) fn display_width(s: &str) -> usize {
    s.chars().map(char_display_width).sum()
}

fn char_display_width(c: char) -> usize {
    let cp = c as u32;
    if matches!(
        cp,
        0x0300..=0x036F
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200B..=0x200D
            | 0x2060
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
    ) {
        return 0;
    }
    if matches!(
        cp,
        0x1100..=0x115F
            | 0x2300..=0x23FF
            | 0x2600..=0x27BF
            | 0x2E80..=0x303F
            | 0x3040..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7AF
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6B
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x3FFFF
    ) {
        return 2;
    }
    1
}

fn push_spaces(buf: &mut String, count: usize) {
    for _ in 0..count {
        buf.push(' ');
    }
}

fn split_lines_with_sep(text: &str) -> (Vec<&str>, &str) {
    let sep = if let Some(idx) = text.find('\n') {
        if idx > 0 && text.as_bytes()[idx - 1] == b'\r' {
            "\r\n"
        } else {
            "\n"
        }
    } else {
        ""
    };

    if sep.is_empty() {
        (vec![text], "")
    } else {
        (text.split(sep).collect(), sep)
    }
}

fn merge_blocks(
    mut blocks: Vec<(usize, usize, Option<HashSet<TokenType>>)>,
) -> Vec<(usize, usize, Option<HashSet<TokenType>>)> {
    if blocks.is_empty() {
        return blocks;
    }
    blocks.sort_by_key(|b| (b.0, b.1));
    let mut merged: Vec<(usize, usize, Option<HashSet<TokenType>>)> =
        Vec::with_capacity(blocks.len());

    for (start, end, kinds) in blocks {
        if let Some(last) = merged.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
            last.2 = match (&last.2, kinds) {
                (Some(a), Some(b)) => {
                    let inter: HashSet<TokenType> = a.intersection(&b).copied().collect();
                    (!inter.is_empty()).then_some(inter)
                }
                _ => None,
            };
        } else {
            merged.push((start, end, kinds));
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_align_eq(input: &str, line: usize, expected: &str) {
        assert_eq!(align_around_cursor(input, line), expected);
    }

    fn assert_not_aligned(input: &str, line: usize) {
        assert_eq!(align_around_cursor(input, line), input);
    }

    #[test]
    fn aligns_only_same_bracket_structure_lines() {
        let input = "\
var index = 0;
j = 1;
for (i=1; i<100; i++) {";
        let expected = "\
var index = 0;
j         = 1;
for (i=1; i<100; i++) {";
        assert_align_eq(input, 0, expected);
    }

    #[test]
    fn assignment_takes_precedence_over_left_hand_comma() {
        let input = "var index = 0;\ni, j = 1;";
        let expected = "var index = 0;\ni, j      = 1;";
        assert_align_eq(input, 0, expected);
    }

    #[test]
    fn aligns_outer_colon_and_assignment_without_splitting_nested_generics() {
        let input = concat!(
            "    private val components: MutableList<HeroComponentData> = mutableListOf()\n",
            "    private val attributesCache: MutableMap<Boolean, Map<Int, Int>> = HashMap(2)",
        );
        let expected = concat!(
            "    private val components     : MutableList<HeroComponentData>     = mutableListOf()\n",
            "    private val attributesCache: MutableMap<Boolean, Map<Int, Int>> = HashMap(2)",
        );
        assert_align_eq(input, 0, expected);
        assert_eq!(align_range(input, 0, 1), expected);
    }

    #[test]
    fn aligns_only_contiguous_lines() {
        let input = "\
var noalign          = 0;

var align          = 0;
j      = 1;

var noalign          = 0;";
        let expected = "\
var noalign          = 0;

var align = 0;
j         = 1;

var noalign          = 0;";
        assert_align_eq(input, 3, expected);
    }

    #[test]
    fn aligns_only_lines_with_common_tokens() {
        let input = "\
listOf(1,2,3)
let i = 1
let defaultParam=DiscoverListDC.create({
  title:title,
});";
        let expected = "\
listOf(1,2,3)
let i            = 1
let defaultParam = DiscoverListDC.create({
  title:title,
});";
        assert_align_eq(input, 1, expected);
    }

    #[test]
    fn aligns_two_lines_and_trailing_comma_rules() {
        let input = "var index = 0;\nj = 1;";
        let expected = "var index = 0;\nj         = 1;";
        assert_align_eq(input, 0, expected);

        let comma_input = "\
listOf(
    listOf(1,\"hello\",2),
    listOf(1, \"hello world\", \"good\", \"bye\"),
)";
        let comma_expected = "\
listOf(
    listOf(1, \"hello\"      , 2),
    listOf(1, \"hello world\", \"good\", \"bye\"),
)";
        assert_align_eq(comma_input, 1, comma_expected);
    }

    #[test]
    fn aligns_all_assignment_operators_and_multiple_delimiters() {
        for op in ["=", ":=", "+=", "-=", "*=", "/="] {
            let input = format!("var index{op}0;\nj {op}1;");
            let expected = format!("var index {op} 0;\nj         {op} 1;");
            assert_align_eq(&input, 0, &expected);
        }

        let mixed_walrus = "a = 1\nlonger := 2";
        let expected_walrus = "a       = 1\nlonger := 2";
        assert_align_eq(mixed_walrus, 0, expected_walrus);

        let multi_in = "var index = 123 += 123;\nj = 1=1234;";
        let multi_exp = "var index = 123 += 123;\nj         = 1    = 1234;";
        assert_align_eq(multi_in, 0, multi_exp);
    }

    #[test]
    fn aligns_fat_arrows_while_preserving_block_lambdas() {
        let php = "'host' => 'localhost',\n'timeout' => 30,";
        let php_exp = "'host'    => 'localhost',\n'timeout' => 30,";
        assert_align_eq(php, 0, php_exp);

        let rust_match = "Some(x) => handle(x),\nNone => fallback(),";
        let rust_exp = "Some(x) => handle(x),\nNone    => fallback(),";
        assert_align_eq(rust_match, 0, rust_exp);

        assert_not_aligned("  some.then((response)=>{\n    let data = response.data;", 0);
    }

    #[test]
    fn aligns_colons_and_json() {
        let input = "tagName: 'tile-hero'\nNames: ['hero']";
        let expected = "tagName: 'tile-hero'\nNames  : ['hero']";
        assert_align_eq(input, 0, expected);

        let json_in = "{\n  \"HOME_HERO_AREA\" : \"home__hero-area\",\n  \"PDP_HERO_AREA\" : \"[data-element-id='pdp__hero-area']\",\n}";
        let json_exp = "{\n  \"HOME_HERO_AREA\": \"home__hero-area\",\n  \"PDP_HERO_AREA\" : \"[data-element-id='pdp__hero-area']\",\n}";
        assert_align_eq(json_in, 1, json_exp);
    }

    #[test]
    fn aligns_cjk_wide_characters_by_visual_column_width() {
        let input = "\"姓名\": \"张三\",\n\"age\": 18,";
        let expected = "\"姓名\": \"张三\",\n\"age\" : 18,";
        assert_align_eq(input, 0, expected);
    }

    #[test]
    fn ignores_non_alignable_lines_and_comparators() {
        assert_not_aligned("(0;i<1;++i){", 0);
        assert_not_aligned(
            ".dev-summary.tile::hover .dev-cover-image {}\n.live-summary.tile::hover .dev-cover-image {\n}",
            0,
        );
        assert_not_aligned("  some.then((response)->{\n    let data = response.data;", 0);
        assert_not_aligned("switch (true) {\n  case false:\n    return null;\n}", 1);
        assert_not_aligned("if (a == 1) {\n  let b = 2;", 0);
    }

    #[test]
    fn skips_delimiters_inside_string_literals() {
        let input = "mp('my,key', 'my,other')\nmp('my,other', 'my,other')";
        let expected = "mp('my,key'  , 'my,other')\nmp('my,other', 'my,other')";
        assert_align_eq(input, 0, expected);

        let unclosed = "mp(\"my=other\nvar mpItem = {";
        assert_align_eq(unclosed, 0, unclosed);
    }

    #[test]
    fn preserves_multiline_template_triple_quoted_strings_and_block_comments() {
        let ts = "\
const template = `
  a = 1
  longer = 2
`;";
        assert_not_aligned(ts, 1);
        assert_eq!(align_range(ts, 1, 2), ts);

        let py = "\
sql = \"\"\"
  key = 1
  longer_key = 2
\"\"\"";
        assert_not_aligned(py, 1);
        assert_eq!(align_range(py, 1, 2), py);

        let comment = "\
/*
  a = 1;
  longer = 2;
*/";
        assert_not_aligned(comment, 1);
        assert_eq!(align_range(comment, 1, 2), comment);
    }

    #[test]
    fn aligns_eol_comments_across_languages() {
        let input = "\
// @formatter:off
var index = 0; // comment1
j = 1000; // comment2
// @formatter:on";
        let expected = "\
// @formatter:off
var index = 0;    // comment1
j         = 1000; // comment2
// @formatter:on";
        assert_align_eq(input, 1, expected);

        let with_plain = "var index = 0; // comment1\nj = 1000; // comment2\nk = 10;";
        let exp_plain = "var index = 0;    // comment1\nj         = 1000; // comment2\nk         = 10;";
        assert_align_eq(with_plain, 1, exp_plain);

        let hash_in = "host = \"localhost\" # db host\nport = 5432 # db port";
        let hash_exp = "host = \"localhost\" # db host\nport = 5432        # db port";
        assert_align_eq(hash_in, 0, hash_exp);

        let lua_in = "local a = 1 -- short\nlocal longer = 200 -- second";
        let lua_exp = "local a      = 1   -- short\nlocal longer = 200 -- second";
        assert_align_eq(lua_in, 0, lua_exp);

        let css_in = "--primary-color: #fff;\n--bg: #000;";
        let css_exp = "--primary-color: #fff;\n--bg           : #000;";
        assert_align_eq(css_in, 0, css_exp);
    }

    #[test]
    fn aligns_selected_range_and_comma_first_style() {
        let input = "\
noalign = 1;
var index = 0; // comment1
j = 1000; // comment2
  // noalign
k = 10;
index = 10;
noalign = 1;";
        let expected = "\
noalign = 1;
var index = 0;    // comment1
j         = 1000; // comment2
  // noalign
k         = 10;
index     = 10;
noalign = 1;";
        assert_eq!(align_range(input, 1, 5), expected);

        let comma_first_in = "0\n    ,1\n    ,23,12\n    ,123,413,515";
        let comma_first_exp = "0\n    , 1\n    , 23 , 12\n    , 123, 413, 515";
        assert_align_eq(comma_first_in, 1, comma_first_exp);
    }

    #[test]
    fn compute_block_edits_handles_crlf_utf16_and_selection_tail() {
        let doc = "let a = \"😀\";\r\nlet longer = 1;\r\n";
        let sel = Range::new(Position::new(0, 0), Position::new(2, 0));
        let edits = compute_block_edits(doc, &[sel]);
        assert_eq!(edits.len(), 1);
        assert_eq!(
            edits[0].range,
            Range::new(
                Position::new(0, 0),
                Position::new(1, "let longer = 1;".encode_utf16().count() as u32),
            )
        );
        assert_eq!(edits[0].text, "let a      = \"😀\";\r\nlet longer = 1;");
    }

    #[test]
    fn compute_block_edits_merges_overlapping_cursors() {
        let doc = "a = 1;\nbb = 2;\n\nc = 3;\nddd = 4;";
        let cursors = vec![
            Range::new(Position::new(0, 0), Position::new(0, 0)),
            Range::new(Position::new(1, 0), Position::new(1, 0)),
            Range::new(Position::new(3, 0), Position::new(3, 0)),
        ];
        let edits = compute_block_edits(doc, &cursors);
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[0].text, "a  = 1;\nbb = 2;");
        assert_eq!(edits[1].text, "c   = 3;\nddd = 4;");
    }
}
