# Smart Align

Smart vertical code alignment for OpenIDEA, inspired by `intellij-smart-align` and Better Align.

## Features

- **Align around cursor**: Place your cursor on any line of an assignment, key-value, or argument block — Smart Align automatically detects contiguous lines sharing the same delimiter types and aligns them vertically.
- **Align selected text**: Select one or more ranges to align only the chosen lines in a single undoable step.
- **Literal & comparator aware**: Ignores delimiters inside string literals (`'...'`, `"..."`, `` `...` ``), block comments (`/* ... */`), and comparators/operators (`==`, `!=`, `=>`, `=<`, `>=`, `<=`, `->`, `::`).
- **Trailing comments**: Aligns trailing `//` and `#` comments into one column while leaving comment-only lines untouched.

## Example

Before:

```ts
let short = 1; // first
let muchLongerName += 200; // second
```

After (`Ctrl+Alt+Shift+A` / `Cmd+Option+Shift+A`):

```ts
let short           = 1;   // first
let muchLongerName += 200; // second
```

## Usage

- **Windows / Linux**: `Ctrl+Alt+Shift+A`
- **macOS**: `Cmd+Option+Shift+A`
- **Context Menu**: Right-click in the editor → **Smart Align**
- **Find Action**: Search **Smart Align**

## Permissions

- `editor.read`: Reads active editor text and cursor/selection ranges.
- `editor.write`: Applies aligned edits as a single undoable change.
