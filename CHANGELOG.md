## 0.1.1

- Preserve multiline string literals (`` `...` ``, `"""..."""`, `'''...'''`) and multiline block comments (`/* ... */`) when auto-detecting blocks or aligning selections starting inside continuation lines.
- Add public-command regression tests for cursors and selections inside multiline template literals.

## 0.1.0

- Initial release of Smart Align for OpenIDEA.
- Auto-detect contiguous blocks around the cursor or align explicit selections.
- Support assignments (`=`, `+=`, `-=`, `*=`, `/=`), colons (`:`), commas (`,`), and trailing comments (`//`, `#`).
- Ignore delimiters inside string literals, block comments, and comparators (`==`, `!=`, `=>`, `=<`, `>=`, `<=`, `->`, `::`).
- Default shortcut `Ctrl+Alt+Shift+A` (`Cmd+Option+Shift+A` on macOS) and editor context menu entry.
