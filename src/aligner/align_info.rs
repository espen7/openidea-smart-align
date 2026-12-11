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

//! Alignment spacing configuration per [`TokenType`].

use super::token::TokenType;

/// Spacing and alignment policy for a single alignable [`TokenType`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlignInfo {
    /// The delimiter token type governed by this rule.
    pub kind: TokenType,
    /// Minimum number of spaces inserted to the left of the delimiter.
    pub left_padding: usize,
    /// Minimum number of spaces inserted to the right of the delimiter when
    /// another non-comment token follows on the same line.
    pub right_padding: usize,
    /// Whether to align this delimiter even when it is the last delimiter
    /// before the end of the line (or before a trailing comment).
    pub align_last: bool,
}

impl AlignInfo {
    /// Creates a new [`AlignInfo`] rule.
    pub const fn new(
        kind: TokenType,
        left_padding: usize,
        right_padding: usize,
        align_last: bool,
    ) -> Self {
        Self { kind, left_padding, right_padding, align_last }
    }
}

/// Collection of [`AlignInfo`] rules defining which tokens participate in
/// alignment and how padding around them is formatted.
#[derive(Clone, Debug)]
pub struct AlignConfig {
    rules: Vec<AlignInfo>,
}

impl AlignConfig {
    /// Creates an [`AlignConfig`] with the default Smart Align spacing rules:
    ///
    /// - `Assign` (`=`, `:=`, `+=`, `-=`, `*=`, `/=`): 1 space left, 1 space right, align trailing.
    /// - `FatArrow` (`=>`): 1 space left, 1 space right, align trailing.
    /// - `Colon` (`:`): 0 spaces left, 1 space right, do not align trailing (`case foo:`).
    /// - `Comma` (`,`): 0 spaces left, 1 space right, do not align trailing.
    /// - `EndOfLineComment` (`//`, `#`, `--`): 1 space left, 0 spaces right.
    pub fn default_rules() -> Self {
        Self {
            rules: vec![
                AlignInfo::new(TokenType::Assign, 1, 1, true),
                AlignInfo::new(TokenType::FatArrow, 1, 1, true),
                AlignInfo::new(TokenType::Colon, 0, 1, false),
                AlignInfo::new(TokenType::Comma, 0, 1, false),
                AlignInfo::new(TokenType::EndOfLineComment, 1, 0, false),
            ],
        }
    }

    /// Returns all alignable [`TokenType`]s, including trailing comments.
    pub fn all_token_types(&self) -> Vec<TokenType> {
        self.rules.iter().map(|r| r.kind).collect()
    }

    /// Returns all alignable [`TokenType`]s excluding [`TokenType::EndOfLineComment`].
    pub fn code_token_types(&self) -> Vec<TokenType> {
        self.rules
            .iter()
            .map(|r| r.kind)
            .filter(|k| *k != TokenType::EndOfLineComment)
            .collect()
    }

    /// Looks up the [`AlignInfo`] rule for `kind`, if configured.
    pub fn get(&self, kind: TokenType) -> Option<AlignInfo> {
        self.rules.iter().copied().find(|r| r.kind == kind)
    }
}
