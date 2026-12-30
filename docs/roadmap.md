# Roadmap — mako-sdk

The SDK evolves **driven by real consumers** (never built in a vacuum).

## Current State & Next Session (2026-12-30)

- **Branch / CI:** `main` at `dc14b09` — CI green on both `windows-latest` and `ubuntu-latest` (run `52705929815`, 118 tests passing, `fmt` and `clippy -D warnings` clean).
- **Phase 0 & Phase 1 widgets:** complete in code (including `ScrollView`, `Table`, `List`, `Sheet`, `Slider`, `Switch`, `TextField`, `Tooltip`, menu accelerators & submenus, `inspector`/`status_bar`, free resize, native file dialogs, and shared AccessKit `a11y_tree.rs` for Windows + Linux).
- **Immediate manual validations to run next:**
  1. **Windows foreground pass:** run `target\release\mako-settings-validator.exe` following [b3-manual-checklist.md](b3-manual-checklist.md) (Narrator, Microsoft Pinyin + 3rd-party IME, physical drag resize at 100–200% DPI, interactive file selection).
  2. **Linux desktop pass:** run on a real Wayland/X11 session following [linux-parity-checklist.md](linux-parity-checklist.md) (Orca/AT-SPI, IBus/Fcitx5 IME, borderless resize, `zenity`/`kdialog` dialogs, idle RSS/CPU).
- **Release & next crate rules:**
  - **Cutting `v0.3.0`:** once the Windows foreground pass (and any fixes from it) is recorded in [host-gate.md](host-gate.md), bump workspace version to `0.3.0`, tag `v0.3.0`, and update pins in `mako-shell` and `mako-calculator`.
  - **Creating `mako-ipc`:** do **not** add `crates/mako-ipc` speculatively; promote `mako-shell`'s `shell-ipc` protocol into `mako-sdk/crates/mako-ipc` only when Settings v2 (Block S3 in `mako-shell/docs/roadmap.md`) or `mako-calculator` cutover (B6) is ready to consume it.
  - **Active focus across the ecosystem:** `mako-shell` Dock parity & extraction (see `mako-shell/docs/roadmap.md`).

> **Host gate (B3, updated 2026-12-30):** code for Windows (`B3a`–`B3c`) and Linux (`B3d`, compiled & tested on Ubuntu CI, desktop smoke pending) is in `mako-sdk`, and all Phase 1 widgets (including `ScrollView`) are implemented and covered by headless tests. The migration gate remains **NO-GO** until the foreground Windows manual pass ([b3-manual-checklist.md](b3-manual-checklist.md)) and Linux desktop pass ([linux-parity-checklist.md](linux-parity-checklist.md)) are executed and recorded in [host-gate.md](host-gate.md).

> **Shell spike (B5, 2026-12-29):** after the pure contracts and `Capabilities` policy, the first live Dock slice was implemented in `trymakos/mako-shell` at `b711a66`: live glass, forced DWM/DXGI/wallpaper tiers, IPC theme updates, legacy Settings launch, and measured 0% GPU idle. Caveats: Settings is still the legacy binary and recapture is startup/`refresh`/foreground-driven. See [shell-spike.md](shell-spike.md) and that repo's `docs/b5-status.md`; the full Dock feature set and new Settings remain future extraction work.

## Phase 0 — Minimal Core (Pilot: `mako-calculator`)
- [x] Initialize Cargo workspace (`edition = "2024"`, `resolver = "3"`).
- [x] `mako-core`: `QualityTier`, `MotionPreference`, `ThemeId`, `Locale`, and the clock helper; i18n catalogs live in each app.
- [x] `mako-theme`: `ThemeSpec` with **2 contrasting themes** (*Golden Gate* and *macOS 10*).
- [x] `mako-ui`: `MakoApp` (MVU), `taffy` layout, lazy text, minimal widgets (`Stack`, `Grid`, `Button`, `Label`, `Panel`, `ContextMenu`), and layout-driven window resizing.
- [x] `mako-render-cpu`: software dirty-rect renderer (`fontdue` + 2 MiB LRU glyph cache, in-place SDFs, Win32 layered DIB on Windows / `softbuffer` on Linux) with 0% CPU at idle.
- [x] `mako-platform`: native Win32 layered host (Windows 10/11) + `winit`/`softbuffer` host (Linux) + `accesskit`.
- [x] `mako-test`: headless runner to click, type, resize, and inspect `ContextMenu`.
- [x] **Exit criteria:** `mako-calculator` running on Win11 and Linux CI (**0.20–0.30 MiB** Win11 WorkingSet, **10.6 MiB** Linux RSS, **0.000% CPU idle**), live theme switching, 100% of pilot flows covered by `mako-test` (Windows 10 runtime check still pending).

## Phase 1 — Full `WindowScaffold` (Validator: `mako-settings-gate`)

> **Validator status (B3/B4, 2026-12-30):** `crates/mako-settings-gate` exercises General + Appearance, live theme/color/quality switching, `TextField`, `Switch`, `Slider`, `SegmentedControl`, `Tooltip`, `List`, read-only `Table`, modal `Sheet` (`About`), `ScrollView`, `inspector`/`status_bar`, menu accelerators/submenus, free resize, native file dialogs, and AccessKit (`win_a11y` + blind `linux_a11y`). Pending to close the gate: manual Windows verification ([b3-manual-checklist.md](b3-manual-checklist.md)) and real Linux desktop verification ([linux-parity-checklist.md](linux-parity-checklist.md)).
- [x] Complete `WindowScaffold` (`sidebar`, `toolbar`, `inspector`, `status_bar`) with structural `ChromeLayout` switching between *Golden Gate* and *macOS 10*.
- [x] Form, overlay & container widgets: `TextField`, `Switch`/`Toggle`, `Slider`, `SegmentedControl`, `Tooltip`, `List`, read-only `Table`, `ScrollView`, `Sheet`, menu accelerators & submenus.
- [ ] Lightweight Live Apply IPC (`mako-ipc` protocol crate + Named Pipe on Windows / Unix Domain Socket on Linux).

## Phase 2 — GPU, Real Glass & `mako-shell` Support
- [ ] `mako-glass`: port clean optical math and springs from `tidal-glass`.
- [ ] `mako-render-gpu`: DirectComposition/D3D11 (Win10/11) + `wgpu`/Wayland (Linux) with 0% GPU at idle.
- [x] Shell style contracts in `mako-theme` (`DockStyle`, `MenuBarStyle`, `MenuStyle`, `MotionProfile`) - tokens only; not yet consumed by a renderer (B5).
- [x] First shell surface in `mako-shell` with live glass and fallback, measured 0% GPU idle, IPC theme broadcast and Settings launch (Dock slice at `b711a66`; Settings launch uses the legacy binary and recapture is foreground/`refresh`-driven; see [shell-spike.md](shell-spike.md)).
