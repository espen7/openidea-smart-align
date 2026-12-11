# Roadmap & TODO

## v0.2.0 — Alignment Quality & Customizability

- [ ] **Bracket & generic nesting awareness**: Skip commas inside nested `<...>`, `(...)`, `[...]` when outer `=` or `:` delimiters are present (e.g., `private val map: MutableMap<Boolean, Map<Int, Int>> = HashMap(2)` should align on outer `:` and `=`, without splitting inside `MutableMap<...>`).
- [ ] **Same-type column alignment**: Prevent a line's `=` from aligning against another line's `,` in mixed-delimiter blocks.
- [ ] **Configurable settings (`contributes.settings`)**: Allow customizing padding spaces around operators, enabled delimiter groups, and `#` comment behavior via OpenIDEA plugin settings.
