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

//! Token types and data structures used by the Smart Align lexer.

/// Classification of lexical tokens recognized within a single source line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenType {
    /// Assignment operators such as `=`, `:=`, `+=`, `-=`, `*=`, and `/=`.
    Assign,
    /// Fat arrow separator (`=>`) used in match arms, arrays, and maps.
    FatArrow,
    /// Multi-character scope/namespace operators such as `::`.
    Operator,
    /// Arrow tokens such as `->`.
    Arrow,
    /// Comparison or block-lambda tokens (`=<`, `>=`, `<=`, `==`, `!=`, `=> {`)
    /// that must not be treated as alignment delimiters.
    Comparator,
    /// Colon separator (`:`).
    Colon,
    /// Comma separator (`,`).
    Comma,
    /// Quoted string literal (`'...'`, `"..."`, `` `...` ``, `"""..."""`, `'''...'''`).
    StringLiteral,
    /// Trailing end-of-line comment (`// ...`, `# ...`, or `-- ...`).
    EndOfLineComment,
    /// Inline or unclosed block comment (`/* ... */`).
    BlockComment,
    /// Grouping brackets (`(`, `)`, `[`, `]`, `{`, `}`).
    Bracket,
    /// Any other contiguous source text.
    Other,
}

/// A lexical token carrying its [`TokenType`] and exact source slice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    /// The syntactic category of this token.
    pub kind: TokenType,
    /// Raw text of the token.
    pub text: String,
}

impl Token {
    /// Creates a new [`Token`] from its kind and text.
    pub fn new(kind: TokenType, text: impl Into<String>) -> Self {
        Self { kind, text: text.into() }
    }
}
