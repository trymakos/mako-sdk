# mako-ui

- **Safety:** `#![forbid(unsafe_code)]`
- **Responsibility:** Declarative MVU engine (`MakoApp` with injected `now_unix_s`, `ViewContext::now_unix_s`), `taffy` layout, lazy text loading, semantic widgets (`WindowScaffold`, buttons, panels), and the ecosystem's single `ContextMenu`. The CPU renderer owns the byte-bounded LRU glyph cache (2 MiB bitmap budget).
