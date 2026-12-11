## 0.1.2

- Make block detection and delimiter alignment scope- and depth-aware:
  - Skip commas nested inside generics (`<...>`) or brackets (`(...)`, `[...]`) when outer `=` / `:` / `=>` delimiters are present.
  - Isolate blocks by structural bracket depth so statements inside `for (...)` or nested blocks are not pulled into outer assignments.
  - Align delimiters strictly within matching token types (`=`, `=>`, `:`, `,`) instead of cross-aligning heterogeneous operators.
- Add support for Go/Python/SQL `:=` assignment, `=>` fat-arrow alignment (for Rust `match`, PHP arrays, and maps while preserving `=> {` block lambdas), and SQL/Lua `--` end-of-line comments (without affecting `i--`, `--i`, or CSS `--var`).
- Calculate column padding using East Asian display widths so CJK / full-width strings and keys align visually.
- Refine marketplace overview descriptions.

## 0.1.1

- Preserve multiline string literals (`` `...` ``, `"""..."""`, `'''...'''`) and multiline block comments (`/* ... */`) when auto-detecting blocks or aligning selections starting inside continuation lines.
- Add public-command regression tests for cursors and selections inside multiline template literals.

## 0.1.0

- Initial release of Smart Align for OpenIDEA.
- Auto-detect contiguous blocks around the cursor or align explicit selections.
- Support assignments (`=`, `+=`, `-=`, `*=`, `/=`), colons (`:`), commas (`,`), and trailing comments (`//`, `#`).
- Ignore delimiters inside string literals, block comments, and comparators (`==`, `!=`, `=>`, `=<`, `>=`, `<=`, `->`, `::`).
- Default shortcut `Ctrl+Alt+Shift+A` (`Cmd+Option+Shift+A` on macOS) and editor context menu entry.
