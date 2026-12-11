# Smart Align for OpenIDEA

A sandboxed WebAssembly plugin for [OpenIDEA](https://github.com/l0ng-ai/openidea) that provides smart vertical code alignment.

Align your code automatically around assignment operators (`=`, `+=`, `-=`, `*=`, `/=`), colons (`:`), commas (`,`), and trailing end-of-line comments (`//`, `#`) — without manual selection.

## Features

- **Align around cursor**: With no selection, places the cursor on any line of an assignment/key-value/argument block and Smart Align automatically detects contiguous lines sharing the same delimiter types.
- **Align selected text**: With one or more selections, aligns only the selected line ranges as a single undoable edit.
- **Literal & comparator aware**: Ignores delimiters inside string literals (`'...'`, `"..."`, `` `...` ``), block comments (`/* ... */`), and multi-character operators/comparators (`==`, `!=`, `=>`, `=<`, `>=`, `<=`, `->`, `::`).
- **Trailing comment alignment**: Aligns trailing `//` and `#` comments in a unified column while skipping comment-only lines.

### Example

Before:

```ts
let short = 1; // first
let muchLongerName += 200; // second
```

After (`Alt+Shift+-` or `Code › Smart Align`):

```ts
let short           = 1;   // first
let muchLongerName += 200; // second
```

## Usage

1. Place your cursor inside the code block you want to align (or select specific lines).
2. Run **Smart Align** via:
   - Shortcut: `Alt+Shift+-`
   - Editor context menu: Right-click → **Smart Align**
   - Command search: Find Action → **Smart Align**

## Permissions (Capabilities)

This plugin requests only the minimal editor permissions required to function:

- `editor.read`: Reads the active editor's text and cursor/selection positions.
- `editor.write`: Applies the aligned text edits back to the active editor as a single undoable change.

It does **not** request `network`, `process`, `project.write`, or external filesystem capabilities.

## Development

```sh
# Run unit and MockHost integration tests
cargo test

# Build WebAssembly component and validate manifest
openidea-plugin build

# Package and sign for distribution
openidea-plugin pack . --key <publisher>.key --publisher espen7
openidea-plugin check espen7.smart-align-0.1.0.oiplugin
```

## Acknowledgements

Inspired by and ported from [ttyniwa/intellij-smart-align](https://github.com/ttyniwa/intellij-smart-align) (Apache-2.0) and [Better Align](https://marketplace.visualstudio.com/items?itemName=wwm.better-align).

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
