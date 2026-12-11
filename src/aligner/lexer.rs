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

//! Lexical scanner for identifying alignable delimiters while preserving
//! single-line and multiline string literals, comments, and comparators.

use super::token::{Token, TokenType};

/// Persistent lexical state carried across line boundaries when scanning a
/// document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LexState {
    /// Normal source code outside multiline literals or block comments.
    #[default]
    Normal,
    /// Inside an unclosed backtick template/raw string (`` `...` ``).
    BacktickString,
    /// Inside an unclosed triple-double-quoted string (`"""..."""`).
    TripleDoubleQuote,
    /// Inside an unclosed triple-single-quoted string (`'''...'''`).
    TripleSingleQuote,
    /// Inside an unclosed block comment (`/* ... */`).
    BlockComment,
}

/// Result produced by a [`TokenMatcher`] at a given byte offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchOutcome {
    /// Matched lexical token.
    pub token: Token,
    /// Lexical state active immediately after this token (if it remains open
    /// past the end of the line).
    pub next_state: LexState,
}

impl MatchOutcome {
    fn closed(token: Token) -> Self {
        Self { token, next_state: LexState::Normal }
    }

    fn unclosed(token: Token, next_state: LexState) -> Self {
        Self { token, next_state }
    }
}

/// A rule capable of matching a single token starting at a UTF-8 byte offset.
pub trait TokenMatcher {
    /// Attempts to match a token at `text[start..]` and returns it on match.
    ///
    /// Implementations may assume `start` is a valid UTF-8 boundary within `text`.
    fn match_at(&self, text: &str, start: usize) -> Option<MatchOutcome>;
}

/// Matches an exact literal phrase and assigns it a fixed [`TokenType`].
pub struct SimpleMatcher {
    phrase: &'static str,
    kind: TokenType,
}

impl SimpleMatcher {
    /// Creates a new literal matcher for `phrase`.
    pub const fn new(phrase: &'static str, kind: TokenType) -> Self {
        Self { phrase, kind }
    }
}

impl TokenMatcher for SimpleMatcher {
    fn match_at(&self, text: &str, start: usize) -> Option<MatchOutcome> {
        text[start..]
            .starts_with(self.phrase)
            .then(|| MatchOutcome::closed(Token::new(self.kind, self.phrase)))
    }
}

/// Matches `=>` as [`TokenType::FatArrow`] unless it opens a block lambda
/// (`=> {` / `=>{`) or ends the line, in which case it yields
/// [`TokenType::Comparator`] so JS/TS arrow functions are preserved.
pub struct FatArrowMatcher;

impl TokenMatcher for FatArrowMatcher {
    fn match_at(&self, text: &str, start: usize) -> Option<MatchOutcome> {
        let rest = &text[start..];
        if !rest.starts_with("=>") {
            return None;
        }
        let after = rest[2..].trim_start();
        let is_block_or_eol = after.is_empty() || after.starts_with('{');
        let kind = if is_block_or_eol {
            TokenType::Comparator
        } else {
            TokenType::FatArrow
        };
        Some(MatchOutcome::closed(Token::new(kind, "=>")))
    }
}

/// Matches a line comment beginning with `prefix` up to the end of the line.
pub struct EndOfLineCommentMatcher {
    prefix: &'static str,
}

impl EndOfLineCommentMatcher {
    /// Creates a matcher for end-of-line comments starting with `prefix`.
    pub const fn new(prefix: &'static str) -> Self {
        Self { prefix }
    }
}

impl TokenMatcher for EndOfLineCommentMatcher {
    fn match_at(&self, text: &str, start: usize) -> Option<MatchOutcome> {
        text[start..]
            .starts_with(self.prefix)
            .then(|| MatchOutcome::closed(Token::new(TokenType::EndOfLineComment, &text[start..])))
    }
}

/// Matches line comments (`#` or `--`) only when bounded by whitespace or line
/// start/end (or repeated `repeat_char`), avoiding false positives on CSS hex
/// colors (`#fff`), Rust attributes (`#[...]`), decrement operators (`i--` /
/// `--i`), CSS custom properties (`--var`), or CLI flags (`--flag`).
pub struct BoundedCommentMatcher {
    prefix: &'static str,
    repeat_char: char,
}

impl BoundedCommentMatcher {
    /// Creates a bounded end-of-line comment matcher for `prefix`.
    pub const fn new(prefix: &'static str, repeat_char: char) -> Self {
        Self { prefix, repeat_char }
    }
}

impl TokenMatcher for BoundedCommentMatcher {
    fn match_at(&self, text: &str, start: usize) -> Option<MatchOutcome> {
        let rest = &text[start..];
        if !rest.starts_with(self.prefix) {
            return None;
        }
        let preceded_by_boundary = start == 0
            || text[..start]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace);
        if !preceded_by_boundary {
            return None;
        }
        let after = rest[self.prefix.len()..].chars().next();
        let is_comment = after.is_none_or(|c| c.is_whitespace() || c == self.repeat_char);
        is_comment.then(|| MatchOutcome::closed(Token::new(TokenType::EndOfLineComment, rest)))
    }
}

/// Matches a block comment delimited by `start_phrase` and `end_phrase`,
/// transitioning to [`LexState::BlockComment`] when unclosed on the current line.
pub struct BlockCommentMatcher {
    start_phrase: &'static str,
    end_phrase: &'static str,
}

impl BlockCommentMatcher {
    /// Creates a block comment matcher for the given delimiters.
    pub const fn new(start_phrase: &'static str, end_phrase: &'static str) -> Self {
        Self { start_phrase, end_phrase }
    }
}

impl TokenMatcher for BlockCommentMatcher {
    fn match_at(&self, text: &str, start: usize) -> Option<MatchOutcome> {
        let rest = &text[start..];
        if !rest.starts_with(self.start_phrase) {
            return None;
        }
        let search_from = self.start_phrase.len();
        match rest[search_from..].find(self.end_phrase) {
            Some(rel_end) => {
                let slice = &rest[..search_from + rel_end + self.end_phrase.len()];
                Some(MatchOutcome::closed(Token::new(TokenType::BlockComment, slice)))
            }
            None => Some(MatchOutcome::unclosed(
                Token::new(TokenType::BlockComment, rest),
                LexState::BlockComment,
            )),
        }
    }
}

/// Matches a quoted string literal supporting `\` escape sequences.
///
/// When `multiline_state` is `Some(state)`, an unclosed opening delimiter
/// carries `state` across line boundaries until the matching closing delimiter.
pub struct StringMatcher {
    quote: &'static str,
    multiline_state: Option<LexState>,
}

impl StringMatcher {
    /// Creates a single-line string literal matcher for `quote`.
    pub const fn single_line(quote: &'static str) -> Self {
        Self { quote, multiline_state: None }
    }

    /// Creates a multiline string literal matcher for `quote` that transitions
    /// to `state` when left open at the end of a line.
    pub const fn multiline(quote: &'static str, state: LexState) -> Self {
        Self { quote, multiline_state: Some(state) }
    }
}

impl TokenMatcher for StringMatcher {
    fn match_at(&self, text: &str, start: usize) -> Option<MatchOutcome> {
        let rest = &text[start..];
        if !rest.starts_with(self.quote) {
            return None;
        }
        scan_delimited_tail(
            rest,
            self.quote.len(),
            self.quote,
            TokenType::StringLiteral,
            self.multiline_state,
        )
    }
}

fn scan_delimited_tail(
    slice: &str,
    scan_start: usize,
    closing_quote: &str,
    kind: TokenType,
    unclosed_state: Option<LexState>,
) -> Option<MatchOutcome> {
    let mut pos = scan_start;
    while pos < slice.len() {
        let tail = &slice[pos..];
        if tail.starts_with('\\') {
            pos += 1;
            if let Some(escaped) = slice[pos..].chars().next() {
                pos += escaped.len_utf8();
            }
            continue;
        }
        if tail.starts_with(closing_quote) {
            let end = pos + closing_quote.len();
            return Some(MatchOutcome::closed(Token::new(kind, &slice[..end])));
        }
        let ch = tail.chars().next()?;
        pos += ch.len_utf8();
    }

    let token = Token::new(kind, slice);
    Some(match unclosed_state {
        Some(state) => MatchOutcome::unclosed(token, state),
        None => MatchOutcome::closed(token),
    })
}

fn continue_multiline_state(text: &str, state: LexState) -> (Token, usize, LexState) {
    match state {
        LexState::Normal => unreachable!("continue_multiline_state called in Normal state"),
        LexState::BacktickString => {
            let outcome = scan_delimited_tail(text, 0, "`", TokenType::StringLiteral, Some(LexState::BacktickString))
                .expect("scan_delimited_tail always returns Some");
            let consumed = outcome.token.text.len();
            (outcome.token, consumed, outcome.next_state)
        }
        LexState::TripleDoubleQuote => {
            let outcome = scan_delimited_tail(
                text,
                0,
                "\"\"\"",
                TokenType::StringLiteral,
                Some(LexState::TripleDoubleQuote),
            )
            .expect("scan_delimited_tail always returns Some");
            let consumed = outcome.token.text.len();
            (outcome.token, consumed, outcome.next_state)
        }
        LexState::TripleSingleQuote => {
            let outcome = scan_delimited_tail(
                text,
                0,
                "'''",
                TokenType::StringLiteral,
                Some(LexState::TripleSingleQuote),
            )
            .expect("scan_delimited_tail always returns Some");
            let consumed = outcome.token.text.len();
            (outcome.token, consumed, outcome.next_state)
        }
        LexState::BlockComment => match text.find("*/") {
            Some(end_idx) => {
                let end = end_idx + 2;
                (Token::new(TokenType::BlockComment, &text[..end]), end, LexState::Normal)
            }
            None => (Token::new(TokenType::BlockComment, text), text.len(), LexState::BlockComment),
        },
    }
}

/// Longest-match lexical analyzer supporting both single-line tokenization and
/// stateful multiline scanning across a document.
pub struct Lexer {
    matchers: Vec<Box<dyn TokenMatcher>>,
}

impl Lexer {
    /// Creates a new [`Lexer`] from the supplied ordered matchers.
    pub fn new(matchers: Vec<Box<dyn TokenMatcher>>) -> Self {
        Self { matchers }
    }

    /// Creates a [`Lexer`] configured with the default Smart Align token rules.
    pub fn default_rules() -> Self {
        Self::new(vec![
            Box::new(SimpleMatcher::new(":=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("+=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("-=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("*=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("/=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("==", TokenType::Comparator)),
            Box::new(SimpleMatcher::new("!=", TokenType::Comparator)),
            Box::new(FatArrowMatcher),
            Box::new(SimpleMatcher::new("=<", TokenType::Comparator)),
            Box::new(SimpleMatcher::new(">=", TokenType::Comparator)),
            Box::new(SimpleMatcher::new("<=", TokenType::Comparator)),
            Box::new(SimpleMatcher::new("=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("->", TokenType::Arrow)),
            Box::new(SimpleMatcher::new("::", TokenType::Operator)),
            Box::new(SimpleMatcher::new(":", TokenType::Colon)),
            Box::new(SimpleMatcher::new(",", TokenType::Comma)),
            Box::new(SimpleMatcher::new("[", TokenType::Bracket)),
            Box::new(SimpleMatcher::new("]", TokenType::Bracket)),
            Box::new(SimpleMatcher::new("{", TokenType::Bracket)),
            Box::new(SimpleMatcher::new("}", TokenType::Bracket)),
            Box::new(SimpleMatcher::new("(", TokenType::Bracket)),
            Box::new(SimpleMatcher::new(")", TokenType::Bracket)),
            Box::new(StringMatcher::multiline("\"\"\"", LexState::TripleDoubleQuote)),
            Box::new(StringMatcher::multiline("'''", LexState::TripleSingleQuote)),
            Box::new(StringMatcher::single_line("'")),
            Box::new(StringMatcher::single_line("\"")),
            Box::new(StringMatcher::multiline("`", LexState::BacktickString)),
            Box::new(EndOfLineCommentMatcher::new("//")),
            Box::new(BoundedCommentMatcher::new("#", '#')),
            Box::new(BoundedCommentMatcher::new("--", '-')),
            Box::new(BlockCommentMatcher::new("/*", "*/")),
        ])
    }

    /// Tokenizes a single line assuming [`LexState::Normal`] at the start.
    pub fn tokenize(&self, text: &str) -> Vec<Token> {
        self.tokenize_with_state(text, LexState::Normal).0
    }

    /// Tokenizes a single line starting from `entry_state` and returns both
    /// the line's [`Token`]s and the [`LexState`] carried into the next line.
    ///
    /// When multiple matchers match at the current byte position, the matcher
    /// yielding the longest token wins. Unmatched characters are grouped into
    /// [`TokenType::Other`].
    pub fn tokenize_with_state(&self, text: &str, entry_state: LexState) -> (Vec<Token>, LexState) {
        let mut tokens = Vec::new();
        let mut other_start: Option<usize> = None;
        let mut pos = 0;

        if entry_state != LexState::Normal {
            let (token, consumed, next_state) = continue_multiline_state(text, entry_state);
            if !token.text.is_empty() {
                tokens.push(token);
            }
            if next_state != LexState::Normal {
                return (tokens, next_state);
            }
            pos = consumed;
        }

        while pos < text.len() {
            let best = self
                .matchers
                .iter()
                .filter_map(|m| m.match_at(text, pos))
                .max_by_key(|o| o.token.text.len());

            if let Some(outcome) = best {
                if let Some(start) = other_start.take() {
                    tokens.push(Token::new(TokenType::Other, &text[start..pos]));
                }
                pos += outcome.token.text.len();
                tokens.push(outcome.token);
                if outcome.next_state != LexState::Normal {
                    return (tokens, outcome.next_state);
                }
            } else {
                if other_start.is_none() {
                    other_start = Some(pos);
                }
                let ch = text[pos..].chars().next().expect("pos < text.len()");
                pos += ch.len_utf8();
            }
        }

        if let Some(start) = other_start {
            tokens.push(Token::new(TokenType::Other, &text[start..]));
        }

        (tokens, LexState::Normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_matcher_matches_at_offset() {
        let m = SimpleMatcher::new("=", TokenType::Assign);
        assert_eq!(
            m.match_at("=", 0).map(|o| o.token),
            Some(Token::new(TokenType::Assign, "="))
        );
        assert_eq!(
            m.match_at("0=after", 1).map(|o| o.token),
            Some(Token::new(TokenType::Assign, "="))
        );
        assert_eq!(m.match_at("0=after", 0), None);
    }

    #[test]
    fn string_matcher_handles_quotes_and_escapes() {
        for q in ["'", "\"", "`"] {
            let m = StringMatcher::single_line(q);
            let plain = format!("{q}hoge fuga{q}");
            assert_eq!(
                m.match_at(&plain, 0).map(|o| o.token),
                Some(Token::new(TokenType::StringLiteral, plain.clone()))
            );

            let escaped = format!(r#"{q}hoge\{q}fuga{q}"#);
            assert_eq!(
                m.match_at(&escaped, 0).map(|o| o.token),
                Some(Token::new(TokenType::StringLiteral, escaped.clone()))
            );

            let two = format!("{q}hoge{q}fuga{q}");
            assert_eq!(
                m.match_at(&two, 0).map(|o| o.token),
                Some(Token::new(TokenType::StringLiteral, format!("{q}hoge{q}")))
            );

            assert_eq!(m.match_at(&format!(" {escaped}"), 0), None);
            assert_eq!(m.match_at(&escaped, 1), None);
        }
    }

    #[test]
    fn eol_comment_matcher_consumes_rest_of_line() {
        let m = EndOfLineCommentMatcher::new("//");
        assert_eq!(
            m.match_at("// 1", 0).map(|o| o.token),
            Some(Token::new(TokenType::EndOfLineComment, "// 1"))
        );
        assert_eq!(
            m.match_at("0 // 1 // a", 2).map(|o| o.token),
            Some(Token::new(TokenType::EndOfLineComment, "// 1 // a"))
        );
        assert_eq!(m.match_at("0 // 1", 0), None);
        assert_eq!(m.match_at("0 // 1", 3), None);
    }

    #[test]
    fn bounded_comment_matchers_avoid_false_positives() {
        let hash = BoundedCommentMatcher::new("#", '#');
        assert_eq!(
            hash.match_at("# title", 0).map(|o| o.token),
            Some(Token::new(TokenType::EndOfLineComment, "# title"))
        );
        assert_eq!(
            hash.match_at("a = 1 # note", 6).map(|o| o.token),
            Some(Token::new(TokenType::EndOfLineComment, "# note"))
        );
        assert_eq!(
            hash.match_at("a = 1 ## note", 6).map(|o| o.token),
            Some(Token::new(TokenType::EndOfLineComment, "## note"))
        );
        assert_eq!(hash.match_at("color: #fff;", 7), None);
        assert_eq!(hash.match_at("#[derive(Debug)]", 0), None);
        assert_eq!(hash.match_at("foo#bar", 3), None);

        let dash = BoundedCommentMatcher::new("--", '-');
        assert_eq!(
            dash.match_at("-- sql comment", 0).map(|o| o.token),
            Some(Token::new(TokenType::EndOfLineComment, "-- sql comment"))
        );
        assert_eq!(
            dash.match_at("local x = 1 -- lua", 12).map(|o| o.token),
            Some(Token::new(TokenType::EndOfLineComment, "-- lua"))
        );
        assert_eq!(
            dash.match_at("--- doc", 0).map(|o| o.token),
            Some(Token::new(TokenType::EndOfLineComment, "--- doc"))
        );
        assert_eq!(dash.match_at("--primary-color: #fff;", 0), None);
        assert_eq!(dash.match_at("i--;", 1), None);
        assert_eq!(dash.match_at("--count;", 0), None);
    }

    #[test]
    fn fat_arrow_distinguishes_expressions_from_block_lambdas() {
        let m = FatArrowMatcher;
        assert_eq!(
            m.match_at("'a' => 1,", 4).map(|o| o.token),
            Some(Token::new(TokenType::FatArrow, "=>"))
        );
        assert_eq!(
            m.match_at("fn => {", 3).map(|o| o.token),
            Some(Token::new(TokenType::Comparator, "=>"))
        );
        assert_eq!(
            m.match_at("fn =>", 3).map(|o| o.token),
            Some(Token::new(TokenType::Comparator, "=>"))
        );
    }

    #[test]
    fn block_comment_matcher_handles_closed_and_unclosed() {
        let m = BlockCommentMatcher::new("/*", "*/");
        assert_eq!(
            m.match_at("/* 1 */", 0),
            Some(MatchOutcome::closed(Token::new(TokenType::BlockComment, "/* 1 */")))
        );
        assert_eq!(
            m.match_at("0 /* 1 */", 2),
            Some(MatchOutcome::closed(Token::new(TokenType::BlockComment, "/* 1 */")))
        );
        assert_eq!(
            m.match_at("/* 1 /* a */", 0),
            Some(MatchOutcome::closed(Token::new(TokenType::BlockComment, "/* 1 /* a */")))
        );
        assert_eq!(
            m.match_at("/* 1", 0),
            Some(MatchOutcome::unclosed(
                Token::new(TokenType::BlockComment, "/* 1"),
                LexState::BlockComment
            ))
        );
        assert_eq!(
            m.match_at("/* 1 */ after", 0),
            Some(MatchOutcome::closed(Token::new(TokenType::BlockComment, "/* 1 */")))
        );
        assert_eq!(m.match_at("0 /* 1 */", 0), None);
    }

    #[test]
    fn lexer_tracks_multiline_template_and_comment_states() {
        let lexer = Lexer::default_rules();
        let (t0, s0) = lexer.tokenize_with_state("const s = `", LexState::Normal);
        assert_eq!(s0, LexState::BacktickString);
        assert_eq!(t0.last(), Some(&Token::new(TokenType::StringLiteral, "`")));

        let (t1, s1) = lexer.tokenize_with_state("  a = 1", s0);
        assert_eq!(s1, LexState::BacktickString);
        assert_eq!(t1, vec![Token::new(TokenType::StringLiteral, "  a = 1")]);

        let (t2, s2) = lexer.tokenize_with_state("`; let x = 1;", s1);
        assert_eq!(s2, LexState::Normal);
        assert_eq!(
            t2,
            vec![
                Token::new(TokenType::StringLiteral, "`"),
                Token::new(TokenType::Other, "; let x "),
                Token::new(TokenType::Assign, "="),
                Token::new(TokenType::Other, " 1;"),
            ]
        );
    }

    #[test]
    fn lexer_handles_utf8_characters_safely() {
        let lexer = Lexer::default_rules();
        let tokens = lexer.tokenize("let 名字 := \"值\" // 注释");
        assert_eq!(
            tokens,
            vec![
                Token::new(TokenType::Other, "let 名字 "),
                Token::new(TokenType::Assign, ":="),
                Token::new(TokenType::Other, " "),
                Token::new(TokenType::StringLiteral, "\"值\""),
                Token::new(TokenType::Other, " "),
                Token::new(TokenType::EndOfLineComment, "// 注释"),
            ]
        );
    }
}
