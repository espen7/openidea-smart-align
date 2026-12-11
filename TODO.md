# Roadmap & TODO

## Completed (v0.1.2)

- [x] **Bracket & generic nesting awareness**: Skip commas inside nested `<...>`, `(...)`, `[...]` when outer `=`, `:`, or `=>` delimiters are present, and isolate blocks by structural bracket depth.
- [x] **Same-type column alignment**: Prevent a line's `=` from aligning against another line's `,` in mixed-delimiter blocks.
- [x] **Extended delimiters & CJK display width**: Support `:=`, `=>` (non-block), `--` SQL/Lua comments, and 2-column East Asian visual width calculation.

## v0.2.0 — Customizability

- [ ] **Configurable settings (`contributes.settings`)**: Allow customizing padding spaces around operators, enabled delimiter groups, and comment/bracket rules via OpenIDEA plugin settings.
- [ ] **Minimal whitespace-only `TextEdit`s**: Emit surgical whitespace-gap edits instead of whole-line replacements to preserve caret positions inside identifiers/values.
