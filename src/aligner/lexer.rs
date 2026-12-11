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

//! Single-line lexical scanner for identifying alignable delimiters while
//! skipping string literals, comments, and multi-character comparators.

use super::token::{Token, TokenType};

/// A rule capable of matching a single token starting at a UTF-8 byte offset.
pub trait TokenMatcher {
    /// Attempts to match a token at `text[start..]` and returns it on match.
    ///
    /// Implementations may assume `start` is a valid UTF-8 boundary within `text`.
    fn match_at(&self, text: &str, start: usize) -> Option<Token>;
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
    fn match_at(&self, text: &str, start: usize) -> Option<Token> {
        text[start..]
            .starts_with(self.phrase)
            .then(|| Token::new(self.kind, self.phrase))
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
    fn match_at(&self, text: &str, start: usize) -> Option<Token> {
        text[start..]
            .starts_with(self.prefix)
            .then(|| Token::new(TokenType::EndOfLineComment, &text[start..]))
    }
}

/// Matches `#` end-of-line comments in scripting/config languages without
/// misclassifying CSS hex colors (`#fff`) or Rust attributes (`#[derive(...)]`).
pub struct HashCommentMatcher;

impl TokenMatcher for HashCommentMatcher {
    fn match_at(&self, text: &str, start: usize) -> Option<Token> {
        let rest = &text[start..];
        if !rest.starts_with('#') {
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
        // Require `#` to be followed by whitespace, EOF, or another `#` so
        // tokens like `#fff` or `#[attr]` remain normal text.
        let after_hash = rest[1..].chars().next();
        let is_comment = after_hash.is_none_or(|c| c.is_whitespace() || c == '#');
        is_comment.then(|| Token::new(TokenType::EndOfLineComment, rest))
    }
}

/// Matches a block comment delimited by `start_phrase` and `end_phrase`.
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
    fn match_at(&self, text: &str, start: usize) -> Option<Token> {
        let rest = &text[start..];
        if !rest.starts_with(self.start_phrase) {
            return None;
        }
        let search_from = self.start_phrase.len();
        let slice = match rest[search_from..].find(self.end_phrase) {
            Some(rel_end) => &rest[..search_from + rel_end + self.end_phrase.len()],
            None => rest,
        };
        Some(Token::new(TokenType::BlockComment, slice))
    }
}

/// Matches a single-line quoted string literal supporting `\` escape sequences.
pub struct StringMatcher {
    quote: &'static str,
}

impl StringMatcher {
    /// Creates a string literal matcher for `quote`.
    pub const fn new(quote: &'static str) -> Self {
        Self { quote }
    }
}

impl TokenMatcher for StringMatcher {
    fn match_at(&self, text: &str, start: usize) -> Option<Token> {
        let rest = &text[start..];
        if !rest.starts_with(self.quote) {
            return None;
        }

        let mut pos = self.quote.len();
        while pos < rest.len() {
            let tail = &rest[pos..];
            if tail.starts_with('\\') {
                pos += 1;
                if let Some(escaped) = rest[pos..].chars().next() {
                    pos += escaped.len_utf8();
                }
                continue;
            }
            if tail.starts_with(self.quote) {
                let end = pos + self.quote.len();
                return Some(Token::new(TokenType::StringLiteral, &rest[..end]));
            }
            let ch = tail.chars().next()?;
            pos += ch.len_utf8();
        }

        // Unclosed quote: consume to the end of the line so delimiters inside
        // an open string literal are never aligned.
        Some(Token::new(TokenType::StringLiteral, rest))
    }
}

/// Longest-match lexical analyzer operating on a single line of text.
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
            Box::new(SimpleMatcher::new("+=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("-=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("*=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("/=", TokenType::Assign)),
            Box::new(SimpleMatcher::new("==", TokenType::Comparator)),
            Box::new(SimpleMatcher::new("!=", TokenType::Comparator)),
            Box::new(SimpleMatcher::new("=>", TokenType::Comparator)),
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
            Box::new(StringMatcher::new("'")),
            Box::new(StringMatcher::new("\"")),
            Box::new(StringMatcher::new("`")),
            Box::new(EndOfLineCommentMatcher::new("//")),
            Box::new(HashCommentMatcher),
            Box::new(BlockCommentMatcher::new("/*", "*/")),
        ])
    }

    /// Tokenizes a single line into a sequence of [`Token`]s.
    ///
    /// When multiple matchers match at the current byte position, the matcher
    /// yielding the longest token wins. Unmatched characters are grouped into
    /// [`TokenType::Other`].
    pub fn tokenize(&self, text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut other_start: Option<usize> = None;
        let mut pos = 0;

        while pos < text.len() {
            let best = self
                .matchers
                .iter()
                .filter_map(|m| m.match_at(text, pos))
                .max_by_key(|t| t.text.len());

            if let Some(token) = best {
                if let Some(start) = other_start.take() {
                    tokens.push(Token::new(TokenType::Other, &text[start..pos]));
                }
                pos += token.text.len();
                tokens.push(token);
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

        tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_matcher_matches_at_offset() {
        let m = SimpleMatcher::new("=", TokenType::Assign);
        assert_eq!(m.match_at("=", 0), Some(Token::new(TokenType::Assign, "=")));
        assert_eq!(m.match_at("0=after", 1), Some(Token::new(TokenType::Assign, "=")));
        assert_eq!(m.match_at("0=after", 0), None);
    }

    #[test]
    fn string_matcher_handles_quotes_and_escapes() {
        for q in ["'", "\"", "`"] {
            let m = StringMatcher::new(q);
            let plain = format!("{q}hoge fuga{q}");
            assert_eq!(m.match_at(&plain, 0), Some(Token::new(TokenType::StringLiteral, plain.clone())));

            let escaped = format!(r#"{q}hoge\{q}fuga{q}"#);
            assert_eq!(
                m.match_at(&escaped, 0),
                Some(Token::new(TokenType::StringLiteral, escaped.clone()))
            );

            let two = format!("{q}hoge{q}fuga{q}");
            assert_eq!(
                m.match_at(&two, 0),
                Some(Token::new(TokenType::StringLiteral, format!("{q}hoge{q}")))
            );

            assert_eq!(m.match_at(&format!(" {escaped}"), 0), None);
            assert_eq!(m.match_at(&escaped, 1), None);
        }
    }

    #[test]
    fn eol_comment_matcher_consumes_rest_of_line() {
        let m = EndOfLineCommentMatcher::new("//");
        assert_eq!(m.match_at("// 1", 0), Some(Token::new(TokenType::EndOfLineComment, "// 1")));
        assert_eq!(m.match_at("0 // 1 // a", 2), Some(Token::new(TokenType::EndOfLineComment, "// 1 // a")));
        assert_eq!(m.match_at("0 // 1", 0), None);
        assert_eq!(m.match_at("0 // 1", 3), None);
    }

    #[test]
    fn hash_comment_matcher_avoids_css_hex_and_rust_attrs() {
        let m = HashCommentMatcher;
        assert_eq!(m.match_at("# title", 0), Some(Token::new(TokenType::EndOfLineComment, "# title")));
        assert_eq!(m.match_at("a = 1 # note", 6), Some(Token::new(TokenType::EndOfLineComment, "# note")));
        assert_eq!(m.match_at("a = 1 ## note", 6), Some(Token::new(TokenType::EndOfLineComment, "## note")));
        assert_eq!(m.match_at("color: #fff;", 7), None);
        assert_eq!(m.match_at("#[derive(Debug)]", 0), None);
        assert_eq!(m.match_at("foo#bar", 3), None);
    }

    #[test]
    fn block_comment_matcher_handles_closed_and_unclosed() {
        let m = BlockCommentMatcher::new("/*", "*/");
        assert_eq!(m.match_at("/* 1 */", 0), Some(Token::new(TokenType::BlockComment, "/* 1 */")));
        assert_eq!(m.match_at("0 /* 1 */", 2), Some(Token::new(TokenType::BlockComment, "/* 1 */")));
        assert_eq!(m.match_at("/* 1 /* a */", 0), Some(Token::new(TokenType::BlockComment, "/* 1 /* a */")));
        assert_eq!(m.match_at("/* 1", 0), Some(Token::new(TokenType::BlockComment, "/* 1")));
        assert_eq!(m.match_at("/* 1 */ after", 0), Some(Token::new(TokenType::BlockComment, "/* 1 */")));
        assert_eq!(m.match_at("0 /* 1 */", 0), None);
    }

    #[test]
    fn lexer_handles_utf8_characters_safely() {
        let lexer = Lexer::default_rules();
        let tokens = lexer.tokenize("let 名字 = \"值\" // 注释");
        assert_eq!(
            tokens,
            vec![
                Token::new(TokenType::Other, "let 名字 "),
                Token::new(TokenType::Assign, "="),
                Token::new(TokenType::Other, " "),
                Token::new(TokenType::StringLiteral, "\"值\""),
                Token::new(TokenType::Other, " "),
                Token::new(TokenType::EndOfLineComment, "// 注释"),
            ]
        );
    }
}
