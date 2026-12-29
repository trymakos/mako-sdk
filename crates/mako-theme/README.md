# mako-theme

- **Safety:** `#![forbid(unsafe_code)]`
- **Responsibility:** `ThemeSpec`, Light/Dark tokens, `ChromeLayout` for `WindowScaffold`, `WidgetPainter`, Shell surface styles (`DockStyle`, `MenuBarStyle`, `MenuStyle`), and macOS-era themes (e.g., *Golden Gate* and *macOS 10*). The shell style tokens and `MotionProfile` are pure contracts in `shell.rs`; no renderer reads them yet (see [shell-spike.md](../../docs/shell-spike.md)).
