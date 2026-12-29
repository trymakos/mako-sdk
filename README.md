# Mako SDK

Modular, portable, ultra-low-RAM foundation for the **Mako** ecosystem (Windows 10, Windows 11, and Linux).

License: **GNU General Public License v3.0** (`GPL-3.0-only`). See [LICENSE](LICENSE).

## Principles

- **Minimum possible RAM:** Lightweight apps run without a GPU context (`mako-render-cpu` with dirty-rect updates, target ~8–20 MB) and use lazy font loading.
- **0% CPU / 0% GPU at idle:** Event-driven loops; once springs and animations settle, zero frames are rendered.
- **Hardware-inclusive:** Built-in Quality Tiers (`High`, `Balanced`, `Lite`) scale from modern 120 Hz desktops down to legacy **4 GB RAM** machines with integrated graphics.
- **Declarative UI + Structural Themes:** Apps declare semantic roles (`WindowScaffold`, `Button::Primary`, `ContextMenu`) while `mako-theme` transforms both visuals **and chrome layout** across macOS eras (e.g., *Golden Gate / Liquid Glass* ↔ *macOS 10 / Aqua*).
- **True portability:** Windows 10, Windows 11, and Linux.

## Planned Workspace Layout

| Directory | Safety | Responsibility |
| --- | --- | --- |
| `crates/mako-core` | `#![forbid(unsafe_code)]` | Shared domain types, preferences, Quality Tiers, `Locale`, and the clock helper; i18n catalogs stay app-local |
| `crates/mako-theme` | `#![forbid(unsafe_code)]` | Style Engine, tokens, `ChromeLayout`, macOS-era themes |
| `crates/mako-glass` | `#![forbid(unsafe_code)]` | Pure optical math and spring physics (refraction, SDF, springs) |
| `crates/mako-ui` | `#![forbid(unsafe_code)]` | Declarative MVU engine, `taffy` layout, lazy text, `accesskit`, widgets & `ContextMenu` |
| `crates/mako-render-cpu` | `#![forbid(unsafe_code)]` | Lightweight dirty-rect CPU backend (`tiny-skia` + `softbuffer`, zero GPU) |
| `crates/mako-render-gpu` | Isolated FFI | On-demand GPU/compositor backend (D3D11/DComp on Win10/11; `wgpu`/Wayland) |
| `crates/mako-platform` | Isolated FFI | Windowing/input (`winit`), clipboard, native dialogs, OS integration |
| `crates/mako-test` | `#![forbid(unsafe_code)]` | Headless test runner for apps, layout, and menus without opening real windows |

## Documentation

- [SDK Architecture](docs/architecture.md)
- [Theme System (macOS Eras)](docs/theme-system.md)
- [Host Gate (B3) — Decision Record](docs/host-gate.md)
- [Shell Spike (B5) - Contracts and Extraction Map](docs/shell-spike.md)
- [Phased Roadmap](docs/roadmap.md)
- [Engineering & AI Rules](AGENTS.md)
