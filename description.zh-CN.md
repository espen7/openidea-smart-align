# Smart Align（智能对齐）

面向 OpenIDEA 的垂直代码对齐插件，灵感来自 `intellij-smart-align` 与 Better Align。

## 核心特性

- **光标自动识别对齐块**：无需手动框选，将光标放在连续代码块的任意一行，即可自动识别拥有相同对齐符号（`=`、`+=`、`-=`、`*=`、`/=`、`:`、`,`）的连续行并垂直对齐。
- **选区对齐与多光标支持**：支持框选指定行或多选区对齐，所有修改合并为**单步可撤销（Ctrl+Z / Cmd+Z）**操作。
- **智能跳过字面量与运算符**：自动忽略字符串（`'...'`、`"`、`` `...` ``）、块注释（`/* ... */`）及多字符比较符/箭头（`==`、`!=`、`=>`、`=<`、`>=`、`<=`、`->`、`::`）中的符号。
- **行尾注释对齐**：将 `//` 与 `#` 行尾注释统一对齐到右侧同一列，并原样保留纯注释行。

## 使用效果

对齐前：

```ts
let short = 1; // first
let muchLongerName += 200; // second
```

对齐后（`Ctrl+Alt+Shift+A` / `Cmd+Option+Shift+A`）：

```ts
let short           = 1;   // first
let muchLongerName += 200; // second
```

## 触发方式

- **Windows / Linux**：`Ctrl+Alt+Shift+A`
- **macOS**：`Cmd+Option+Shift+A`
- **右键菜单**：代码区右键 → **Smart Align**
- **命令搜索**：Find Action 中搜索 **Smart Align**

## 权限说明

- `editor.read`：读取当前编辑器文本内容及光标/选区位置。
- `editor.write`：将对齐结果作为单次可撤销编辑写入当前编辑器。
