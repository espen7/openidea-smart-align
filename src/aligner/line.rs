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

//! Tokenized line representation and contiguous range helpers.

use std::collections::HashSet;

use super::token::{Token, TokenType};

/// A single tokenized source line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Ordered tokens covering the entire raw text of the line.
    pub tokens: Vec<Token>,
}

impl Line {
    /// Wraps a sequence of tokens into a [`Line`].
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens }
    }

    /// Trims surrounding whitespace adjacent to any token whose kind is in
    /// `target_types`, while preserving leading line indentation.
    ///
    /// Empty tokens produced by trimming are removed afterward so subsequent
    /// indexing sees a normalized token stream.
    pub fn trim_around(&mut self, target_types: &[TokenType]) {
        let len = self.tokens.len();
        for i in 0..len {
            if !target_types.contains(&self.tokens[i].kind) {
                continue;
            }
            if i > 0 {
                let keep_leading_indent = i == 1 && self.tokens[0].text.trim().is_empty();
                if !keep_leading_indent {
                    let trimmed = self.tokens[i - 1].text.trim_end().to_owned();
                    self.tokens[i - 1].text = trimmed;
                }
            }
            if i + 1 < len {
                let trimmed = self.tokens[i + 1].text.trim_start().to_owned();
                self.tokens[i + 1].text = trimmed;
            }
        }
        self.tokens.retain(|t| !t.text.is_empty());
    }

    /// Returns the subset of `target_types` that appear at least once in this line.
    pub fn intersect(&self, target_types: &[TokenType]) -> HashSet<TokenType> {
        self.tokens
            .iter()
            .map(|t| t.kind)
            .filter(|k| target_types.contains(k))
            .collect()
    }

    /// Finds the index of the first token at or after `start` whose kind is in
    /// `target_types`.
    pub fn index_of(&self, target_types: &[TokenType], start: usize) -> Option<usize> {
        self.tokens
            .iter()
            .enumerate()
            .skip(start)
            .find_map(|(i, t)| target_types.contains(&t.kind).then_some(i))
    }

    /// Concatenates the raw text of tokens in `start..end`.
    pub fn raw_text_between(&self, start: usize, end: usize) -> String {
        let mut out = String::new();
        for token in &self.tokens[start..end] {
            out.push_str(&token.text);
        }
        out
    }

    /// Returns `true` if any token in this line matches one of `target_types`.
    pub fn contains_any(&self, target_types: &[TokenType]) -> bool {
        self.tokens.iter().any(|t| target_types.contains(&t.kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_around_normalizes_whitespace_and_preserves_indent() {
        let mut line = Line::new(vec![
            Token::new(TokenType::Other, " space "),
            Token::new(TokenType::Assign, "="),
            Token::new(TokenType::Other, " space "),
            Token::new(TokenType::Assign, "="),
            Token::new(TokenType::Other, " space "),
        ]);
        line.trim_around(&[TokenType::Assign]);
        assert_eq!(
            line.tokens,
            vec![
                Token::new(TokenType::Other, " space"),
                Token::new(TokenType::Assign, "="),
                Token::new(TokenType::Other, "space"),
                Token::new(TokenType::Assign, "="),
                Token::new(TokenType::Other, "space "),
            ]
        );
    }

    #[test]
    fn trim_around_keeps_leading_indentation_for_comma_first_lines() {
        let mut line = Line::new(vec![
            Token::new(TokenType::Other, "    "),
            Token::new(TokenType::Comma, ","),
            Token::new(TokenType::Other, "   1"),
        ]);
        line.trim_around(&[TokenType::Comma]);
        assert_eq!(
            line.tokens,
            vec![
                Token::new(TokenType::Other, "    "),
                Token::new(TokenType::Comma, ","),
                Token::new(TokenType::Other, "1"),
            ]
        );
    }

    #[test]
    fn intersect_and_index_of_work_as_expected() {
        let line = Line::new(vec![
            Token::new(TokenType::Other, "a"),
            Token::new(TokenType::Assign, "="),
            Token::new(TokenType::Colon, ":"),
        ]);
        let set = line.intersect(&[TokenType::Other, TokenType::Comma]);
        assert_eq!(set, HashSet::from([TokenType::Other]));
        assert_eq!(line.index_of(&[TokenType::Colon, TokenType::Assign], 0), Some(1));
        assert_eq!(line.index_of(&[TokenType::Other], 1), None);
    }
}
