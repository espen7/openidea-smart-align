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
//! Ported from and inspired by [`ttyniwa/intellij-smart-align`](https://github.com/ttyniwa/intellij-smart-align)
//! (Apache-2.0), adapted for OpenIDEA's UTF-16 editor coordinates,
//! document-wide multiline lexical state tracking, and multi-selection
//! [`TextEdit`] generation.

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
/// `'''...'''`) and multiline block comments (`/* ... */`) is tracked from the
/// beginning of `text` so that continuation lines are never mistaken for code,
/// whether triggered by a cursor inside a literal or an explicit selection
/// starting mid-literal.
///
/// - Each **empty selection (cursor)** triggers automatic block detection
///   around `selection.start.line` to find contiguous lines sharing common
///   alignable delimiters.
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

    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for sel in selections {
        if sel.start == sel.end {
            let anchor = (sel.start.line as usize).min(last_line_idx);
            if let Some(block) = detect_block_bounds(&lines, anchor, &config) {
                ranges.push(block);
            }
        } else {
            let start = (sel.start.line as usize).min(last_line_idx);
            let mut end = (sel.end.line as usize).min(last_line_idx);
            if sel.end.character == 0 && end > start {
                end -= 1;
            }
            ranges.push((start, end));
        }
    }

    let merged = merge_line_ranges(ranges);
    let mut edits = Vec::new();

    for (start, end) in merged {
        let aligned_lines = align_block(lines[start..=end].to_vec(), &config);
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
    let Some((start, end)) = detect_block_bounds(&lines, anchor, &config) else {
        return text.to_owned();
    };

    replace_range_in_text(&raw_lines, &lines, start, end, line_sep, &config)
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
    replace_range_in_text(&raw_lines, &lines, start, end, line_sep, &config)
}

fn tokenize_document_lines(raw_lines: &[&str], lexer: &Lexer) -> Vec<Line> {
    let mut lines = Vec::with_capacity(raw_lines.len());
    let mut state = LexState::Normal;
    for raw in raw_lines {
        let (tokens, next_state) = lexer.tokenize_with_state(raw, state);
        lines.push(Line::new(tokens));
        state = next_state;
    }
    lines
}

fn replace_range_in_text(
    raw_lines: &[&str],
    lines: &[Line],
    start: usize,
    end: usize,
    line_sep: &str,
    config: &AlignConfig,
) -> String {
    let formatted = align_block(lines[start..=end].to_vec(), config);

    let mut out = Vec::with_capacity(raw_lines.len());
    out.extend(raw_lines[..start].iter().map(|s| (*s).to_owned()));
    out.extend(formatted);
    out.extend(raw_lines[end + 1..].iter().map(|s| (*s).to_owned()));
    out.join(line_sep)
}

fn detect_block_bounds(lines: &[Line], anchor: usize, config: &AlignConfig) -> Option<(usize, usize)> {
    let code_types = config.code_token_types();
    let all_types = config.all_token_types();

    let mut common_tokens: HashSet<TokenType> = lines[anchor].intersect(&code_types);
    if common_tokens.is_empty() {
        return None;
    }

    let mut start = anchor;
    for i in (0..anchor).rev() {
        let line_tokens = lines[i].intersect(&all_types);
        let shared: HashSet<TokenType> = common_tokens.intersection(&line_tokens).copied().collect();
        if shared.is_empty() {
            break;
        }
        common_tokens = shared;
        start = i;
    }

    let mut end = anchor;
    for (i, line) in lines.iter().enumerate().skip(anchor + 1) {
        let line_tokens = line.intersect(&all_types);
        let shared: HashSet<TokenType> = common_tokens.intersection(&line_tokens).copied().collect();
        if shared.is_empty() {
            break;
        }
        common_tokens = shared;
        end = i;
    }

    Some((start, end))
}

fn align_block(mut lines: Vec<Line>, config: &AlignConfig) -> Vec<String> {
    let count = lines.len();
    let all_types = config.all_token_types();
    let code_types = config.code_token_types();

    let ignorable: Vec<bool> = lines
        .iter()
        .map(|line| !line.contains_any(&code_types))
        .collect();

    for (i, line) in lines.iter_mut().enumerate() {
        if !ignorable[i] {
            line.trim_around(&all_types);
        }
    }

    let mut result_lines = vec![String::new(); count];
    let mut next_token_start = vec![0usize; count];
    let mut completed = vec![false; count];

    loop {
        let mut did_process = false;

        for (i, line) in lines.iter().enumerate() {
            if ignorable[i] || completed[i] {
                continue;
            }
            if let Some(align_idx) = line.index_of(&all_types, next_token_start[i]) {
                result_lines[i].push_str(&line.raw_text_between(next_token_start[i], align_idx));
                if line.tokens[align_idx].kind == TokenType::EndOfLineComment {
                    completed[i] = true;
                }
                next_token_start[i] = align_idx;
            } else {
                result_lines[i].push_str(&line.raw_text_between(next_token_start[i], line.tokens.len()));
                completed[i] = true;
                next_token_start[i] = line.tokens.len();
            }
        }

        let furthest_width = (0..count)
            .filter(|&i| !ignorable[i])
            .map(|i| display_width(&result_lines[i]))
            .max()
            .unwrap_or(0);

        let longest_op_width = lines
            .iter()
            .enumerate()
            .filter(|(i, _)| !ignorable[*i] && !completed[*i])
            .filter_map(|(i, line)| line.tokens.get(next_token_start[i]))
            .map(|t| display_width(&t.text))
            .max()
            .unwrap_or(0);

        for (i, line) in lines.iter().enumerate() {
            if ignorable[i] || completed[i] {
                continue;
            }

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
            did_process = true;
        }

        if !did_process {
            break;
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

fn display_width(s: &str) -> usize {
    s.chars().count()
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

fn merge_line_ranges(mut ranges: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    if ranges.is_empty() {
        return ranges;
    }
    ranges.sort_unstable();
    let mut merged = Vec::with_capacity(ranges.len());
    let mut current = ranges[0];
    for &(start, end) in &ranges[1..] {
        if start <= current.1 {
            current.1 = current.1.max(end);
        } else {
            merged.push(current);
            current = (start, end);
        }
    }
    merged.push(current);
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
        for op in ["=", "+=", "-=", "*=", "/="] {
            let input = format!("var index{op}0;\nj {op}1;");
            let expected = format!("var index {op} 0;\nj         {op} 1;");
            assert_align_eq(&input, 0, &expected);
        }

        let multi_in = "var index = 123 += 123;\nj = 1=1234;";
        let multi_exp = "var index = 123 += 123;\nj         = 1    = 1234;";
        assert_align_eq(multi_in, 0, multi_exp);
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
    fn ignores_non_alignable_lines_and_comparators() {
        assert_not_aligned("(0;i<1;++i){", 0);
        assert_not_aligned(
            ".dev-summary.tile::hover .dev-cover-image {}\n.live-summary.tile::hover .dev-cover-image {\n}",
            0,
        );
        assert_not_aligned("  some.then((response)=>{\n    let data = response.data;", 0);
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
    fn aligns_eol_comments_and_ignores_comment_only_lines() {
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
    }

    #[test]
    fn aligns_hash_comments_in_python_and_toml() {
        let input = "host = \"localhost\" # db host\nport = 5432 # db port";
        let expected = "host = \"localhost\" # db host\nport = 5432        # db port";
        assert_align_eq(input, 0, expected);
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
