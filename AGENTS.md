# AGENTS.md — mako-sdk

Concise, non-negotiable engineering rules for humans and AI agents working on `mako-sdk`.

## Structural Limits (Enforced by `cargo test`)

1. **Max 500 lines per `.rs` file.** Split by responsibility (SRP) before hitting the cap. Never create god files.
2. **`#![forbid(unsafe_code)]` is mandatory** in `mako-core`, `mako-theme`, `mako-glass`, `mako-ui`, `mako-render-cpu`, and `mako-test`. All FFI stays confined to `mako-render-gpu` or `mako-platform` with explicit `// SAFETY:` justifications.
3. **No hardcoded user-facing text:** the SDK ships no shared string catalog. Apps own their catalogs (for example the calculator's `calc-app/src/i18n.rs` plus its `no_loose_text` gate).
4. **RAM and idle cost are hard constraints:**
   - `mako-render-cpu` must never initialize a GPU context.
   - Fonts must load lazily with a bounded LRU glyph cache.
   - 0% CPU and 0% GPU at idle (stop frame timers once springs settle).
5. **YAGNI:** Only add widgets and APIs driven by a real consumer app or an active milestone in `docs/roadmap.md`.
6. **Injected time:** `MakoApp::update` receives `now_unix_s` and `view` reads `ViewContext::now_unix_s`; do not call the system clock inside app or domain code. Tests inject a fixed clock through `TestHarness::set_now_unix_s`.

## Workflow Protocol (Anti-Drift & Anti-Hack)

1. **Challenge before patching:** If you spot broken logic, layer violations, or a request that conflicts with these rules, **STOP and notify the user** before editing.
2. **One failing test per requirement (TDD):** For every requested item, write or identify a failing test before implementing.
3. **No parallel workarounds:** Never duplicate widgets, menus, or drawing paths as a shortcut.
4. **Mandatory verification before completion:**
   - Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace` (includes `architecture_rules`).
   - Report a **Requirement → File(s) → Test → Status** matrix covering 100% of requested items.
