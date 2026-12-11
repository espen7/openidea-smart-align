# Smart Align for OpenIDEA

[English](#features) | [中文说明](#中文说明)

A sandboxed WebAssembly plugin for [OpenIDEA](https://github.com/l0ng-ai/openidea) that provides smart vertical code alignment.

Align your code automatically around assignment operators (`=`, `:=`, `+=`, `-=`, `*=`, `/=`), colons (`:`), fat arrows (`=>`), commas (`,`), and trailing end-of-line comments (`//`, `#`, `--`) — without manual selection.

## Features

- **Align around cursor**: With no selection, place your cursor on any line of an assignment, key-value, match-arm, or argument block and Smart Align automatically detects contiguous lines at the same structural scope.
- **Align selected text**: With one or more selections, aligns only the selected line ranges as a single undoable edit.
- **Scope & generic aware**: Ignores commas nested inside generics (`<...>`) or brackets (`(...)`, `[...]`) when outer assignments or colons are present, and keeps incompatible delimiter types separate.
- **Literal & comparator aware**: Preserves single-line and multiline string literals (`'...'`, `"..."`, `` `...` ``, `"""..."""`, `'''...'''`), block comments (`/* ... */`), and comparators/block lambdas (`==`, `!=`, `=<`, `>=`, `<=`, `->`, `::`, `=> {`).
- **Trailing comment & CJK alignment**: Aligns trailing `//`, `#`, and `--` comments into a unified column while skipping comment-only lines, accounting for East Asian wide characters.

### Example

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

1. Place your cursor inside the code block you want to align (or select specific lines).
2. Run **Smart Align** via:
   - **Windows / Linux**: `Ctrl+Alt+Shift+A`
   - **macOS**: `Cmd+Option+Shift+A`
   - **Editor context menu**: Right-click → **Smart Align**
   - **Command search**: Find Action → **Smart Align**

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
openidea-plugin check espen7.smart-align-0.1.2.oiplugin
```

---

## 中文说明

一款用于 [OpenIDEA](https://github.com/l0ng-ai/openidea) 的沙箱 WebAssembly 智能垂直对齐插件。

- **自动识别对齐块**：无需手动框选，在代码行内触发即可自动聚合同一作用域内包含相同符号的连续行并垂直对齐。
- **选区与多光标**：支持框选指定行及多选区对齐，修改合并为单步可撤销操作。
- **嵌套括号与泛型感知**：外层存在 `=` / `:` / `=>` 时自动跳过泛型（`<...>`）和括号（`(...)`、`[...]`）内部的逗号，避免参数或泛型逗号把主赋值符拉偏，也不会跨符号类型对齐。
- **多语言符号与字面量保护**：支持 `=`、`:=`、`+=`、`-=`、`*=`、`/=`、`:`、`=>`、`,` 以及 `//`、`#`、`--` 行尾注释；完整保留单行/多行字符串、块注释及 `=> {` 块级箭头函数，并按中文 2 列宽计算对齐。
- **快捷键**：Windows / Linux 为 `Ctrl+Alt+Shift+A`，macOS 为 `Cmd+Option+Shift+A`，也可通过编辑器右键菜单 **Smart Align** 触发。
- **最小权限**：仅申请 `editor.read` 与 `editor.write`，不申请网络、进程或文件系统权限。

## Acknowledgements

Inspired by and ported from [ttyniwa/intellij-smart-align](https://github.com/ttyniwa/intellij-smart-align) (Apache-2.0) and [Better Align](https://marketplace.visualstudio.com/items?itemName=wwm.better-align).

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
