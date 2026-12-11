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

//! Tokenized line representation and structural nesting depth tracking.

use std::collections::HashSet;

use super::align_info::AlignConfig;
use super::token::{Token, TokenType};

/// A single tokenized source line enriched with per-token nesting depths and
/// alignment eligibility flags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Ordered tokens covering the entire raw text of the line.
    pub tokens: Vec<Token>,
    /// Structural bracket/generic nesting depth of each token in `tokens`.
    pub depths: Vec<usize>,
    /// Bracket nesting depth inherited at the beginning of this line.
    pub entry_depth: usize,
    /// Marks which tokens in `tokens` participate in alignment for the active block.
    pub alignable: Vec<bool>,
}

impl Line {
    /// Wraps `tokens` into a [`Line`] with all depths initialized to `0`.
    pub fn new(tokens: Vec<Token>) -> Self {
        let len = tokens.len();
        Self {
            tokens,
            depths: vec![0; len],
            entry_depth: 0,
            alignable: vec![false; len],
        }
    }

    /// Wraps `tokens` into a [`Line`] computing per-token structural depths
    /// starting from `entry_depth`, and returns `(line, exit_depth)` for the
    /// following line.
    ///
    /// Tracks `(`, `[`, `{` across lines and pairs `<...>` generic arguments on
    /// the current line when `<` immediately follows an identifier or closing
    /// bracket and is not followed by whitespace.
    pub fn from_tokens_with_depth(tokens: Vec<Token>, entry_depth: usize) -> (Self, usize) {
        let len = tokens.len();
        let mut depths = Vec::with_capacity(len);
        let mut depth = entry_depth;

        for token in &tokens {
            if token.kind == TokenType::Bracket {
                match token.text.as_str() {
                    "(" | "[" | "{" => {
                        depths.push(depth);
                        depth += 1;
                    }
                    ")" | "]" | "}" => {
                        depth = depth.saturating_sub(1);
                        depths.push(depth);
                    }
                    _ => depths.push(depth),
                }
            } else {
                depths.push(depth);
            }
        }

        let generic_boost = compute_generic_nesting(&tokens);
        for (d, boost) in depths.iter_mut().zip(generic_boost) {
            *d += boost;
        }

        let line = Self {
            tokens,
            depths,
            entry_depth,
            alignable: vec![false; len],
        };
        (line, depth)
    }

    /// Computes which token kinds are structurally eligible on this line and
    /// returns `(eligible_code_kinds, effective_depth, has_primary_delimiter)`.
    ///
    /// - If the line contains a primary delimiter (`Assign`, `FatArrow`, or
    ///   `Colon`) at its shallowest code-token depth `min_depth`, only delimiters
    ///   at `depth == min_depth` are eligible (nested commas inside `<...>` or
    ///   `(...)` are excluded).
    /// - Otherwise (pure comma lists), all `Comma` tokens at `depth >= entry_depth`
    ///   are eligible with effective depth `entry_depth`.
    pub fn structural_profile(&self, config: &AlignConfig) -> (HashSet<TokenType>, usize, bool) {
        let code_types = config.code_token_types();
        let mut min_depth: Option<usize> = None;

        for (tok, &d) in self.tokens.iter().zip(&self.depths) {
            if code_types.contains(&tok.kind) {
                min_depth = Some(min_depth.map_or(d, |cur| cur.min(d)));
            }
        }

        let Some(min_d) = min_depth else {
            return (HashSet::new(), self.entry_depth, false);
        };

        let has_primary = self.tokens.iter().zip(&self.depths).any(|(tok, &d)| {
            d == min_d && matches!(tok.kind, TokenType::Assign | TokenType::FatArrow | TokenType::Colon)
        });

        let mut kinds = HashSet::new();
        if has_primary {
            for (tok, &d) in self.tokens.iter().zip(&self.depths) {
                if d == min_d && code_types.contains(&tok.kind) {
                    kinds.insert(tok.kind);
                }
            }
            (kinds, min_d, true)
        } else {
            for (tok, &d) in self.tokens.iter().zip(&self.depths) {
                if d >= self.entry_depth && tok.kind == TokenType::Comma {
                    kinds.insert(TokenType::Comma);
                }
            }
            (kinds, self.entry_depth, false)
        }
    }

    /// Marks which tokens in this line are eligible for alignment given
    /// `allowed_code_kinds` and `config`.
    pub fn mark_alignable(&mut self, allowed_code_kinds: &HashSet<TokenType>, config: &AlignConfig) {
        let (_, eff_depth, has_primary) = self.structural_profile(config);
        for ((tok, &d), slot) in self
            .tokens
            .iter()
            .zip(&self.depths)
            .zip(&mut self.alignable)
        {
            if tok.kind == TokenType::EndOfLineComment {
                *slot = true;
            } else if allowed_code_kinds.contains(&tok.kind) {
                *slot = if has_primary {
                    d == eff_depth
                } else {
                    d >= eff_depth
                };
            } else {
                *slot = false;
            }
        }
    }

    /// Trims surrounding whitespace adjacent to any token currently marked as
    /// `alignable`, while preserving leading line indentation.
    ///
    /// Empty tokens produced by trimming are removed afterward alongside their
    /// metadata so indices stay synchronized.
    pub fn trim_around_alignable(&mut self) {
        let len = self.tokens.len();
        for i in 0..len {
            if !self.alignable[i] {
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

        let mut kept_tokens = Vec::with_capacity(len);
        let mut kept_depths = Vec::with_capacity(len);
        let mut kept_alignable = Vec::with_capacity(len);
        for ((tok, d), a) in self
            .tokens
            .drain(..)
            .zip(self.depths.drain(..))
            .zip(self.alignable.drain(..))
        {
            if !tok.text.is_empty() {
                kept_tokens.push(tok);
                kept_depths.push(d);
                kept_alignable.push(a);
            }
        }
        self.tokens = kept_tokens;
        self.depths = kept_depths;
        self.alignable = kept_alignable;
    }

    /// Trims surrounding whitespace adjacent to any token whose kind is in
    /// `target_types`, while preserving leading line indentation.
    pub fn trim_around(&mut self, target_types: &[TokenType]) {
        for (tok, slot) in self.tokens.iter().zip(&mut self.alignable) {
            *slot = target_types.contains(&tok.kind);
        }
        self.trim_around_alignable();
    }

    /// Returns the subset of `target_types` that appear at least once in this line.
    pub fn intersect(&self, target_types: &[TokenType]) -> HashSet<TokenType> {
        self.tokens
            .iter()
            .map(|t| t.kind)
            .filter(|k| target_types.contains(k))
            .collect()
    }

    /// Finds the index of the first alignable token at or after `start`.
    pub fn next_alignable_from(&self, start: usize) -> Option<usize> {
        self.alignable
            .iter()
            .enumerate()
            .skip(start)
            .find_map(|(i, &is_align)| is_align.then_some(i))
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

    /// Returns `true` if any token in this line is marked alignable (excluding
    /// [`TokenType::EndOfLineComment`]).
    pub fn has_alignable_code(&self) -> bool {
        self.tokens
            .iter()
            .zip(&self.alignable)
            .any(|(t, &a)| a && t.kind != TokenType::EndOfLineComment)
    }

    /// Returns `true` if any token in this line matches one of `target_types`.
    pub fn contains_any(&self, target_types: &[TokenType]) -> bool {
        self.tokens.iter().any(|t| target_types.contains(&t.kind))
    }
}

/// Computes per-token nesting increments from balanced `<...>` generic spans
/// within a single line.
///
/// Only `<` characters preceded immediately by an identifier/closing-bracket
/// character and not followed by whitespace are treated as candidate generic
/// openers, and only pairs matched by `>` on the same line contribute depth.
fn compute_generic_nesting(tokens: &[Token]) -> Vec<usize> {
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    struct Pos {
        tok: usize,
        byte: usize,
    }

    let mut stack: Vec<Pos> = Vec::new();
    let mut spans: Vec<(Pos, Pos)> = Vec::new();
    let mut prev_char: Option<char> = None;

    for (tok_idx, token) in tokens.iter().enumerate() {
        if token.kind != TokenType::Other {
            prev_char = token.text.chars().next_back();
            continue;
        }

        let mut iter = token.text.char_indices().peekable();
        while let Some((byte_idx, ch)) = iter.next() {
            if ch == '<' {
                let next_char = iter.peek().map(|&(_, c)| c).or_else(|| {
                    tokens
                        .get(tok_idx + 1)
                        .and_then(|t| t.text.chars().next())
                });
                let looks_generic_left = prev_char
                    .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '>' | ')' | ']' | ':'));
                let looks_generic_right = next_char.is_some_and(|c| !c.is_whitespace());
                if looks_generic_left && looks_generic_right {
                    stack.push(Pos { tok: tok_idx, byte: byte_idx });
                }
            } else if ch == '>'
                && let Some(open) = stack.pop()
            {
                spans.push((open, Pos { tok: tok_idx, byte: byte_idx }));
            }
            prev_char = Some(ch);
        }
    }

    let mut boosts = vec![0usize; tokens.len()];
    for (tok_idx, boost) in boosts.iter_mut().enumerate() {
        let pos = Pos { tok: tok_idx, byte: 0 };
        *boost = spans
            .iter()
            .filter(|(open, close)| *open < pos && pos <= *close)
            .count();
    }
    boosts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aligner::lexer::Lexer;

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

    #[test]
    fn generic_and_bracket_depth_excludes_nested_commas() {
        let lexer = Lexer::default_rules();
        let config = AlignConfig::default_rules();
        let tokens = lexer.tokenize("private val cache: MutableMap<Boolean, Map<Int, Int>> = HashMap(2)");
        let (line, exit_depth) = Line::from_tokens_with_depth(tokens, 0);
        assert_eq!(exit_depth, 0);
        let (kinds, eff_depth, has_primary) = line.structural_profile(&config);
        assert!(has_primary);
        assert_eq!(eff_depth, 0);
        assert_eq!(kinds, HashSet::from([TokenType::Colon, TokenType::Assign]));
    }
}
