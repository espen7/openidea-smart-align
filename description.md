# Smart Align

Smart vertical code alignment for OpenIDEA.

## Features

- **Align around cursor**: Place your cursor on any line of an assignment, key-value, match-arm, or argument block — Smart Align automatically detects contiguous lines at the same structural scope and aligns them vertically.
- **Align selected text**: Select one or more ranges to align only the chosen lines in a single undoable step.
- **Scope & type aware**: Ignores commas nested inside generics (`<...>`) or brackets (`(...)`, `[...]`) when outer assignments or colons are present, and keeps different delimiter kinds aligned within their own columns.
- **Broad language support**: Aligns assignments (`=`, `:=`, `+=`, `-=`, `*=`, `/=`), colons (`:`), fat arrows (`=>`), commas (`,`), and trailing comments (`//`, `#`, `--`) across Rust, TypeScript/JavaScript, Go, Python, Kotlin, Java, PHP, SQL, Lua, JSON, YAML, and TOML.
- **Literal & comparator aware**: Preserves single-line and multiline string literals (`'...'`, `"..."`, `` `...` ``, `"""..."""`, `'''...'''`), block comments (`/* ... */`), and comparators/block lambdas (`==`, `!=`, `=<`, `>=`, `<=`, `->`, `::`, `=> {`).
- **Wide-character alignment**: Accounts for East Asian / CJK full-width character display columns alongside UTF-16 editor edit ranges.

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
