# Roadmap — mako-sdk

The SDK evolves **driven by real consumers** (never built in a vacuum).

> **Host gate (B3, updated 2026-12-30):** code for Windows (`B3a`–`B3c`) and Linux (`B3d`, implemented blind) is in `mako-sdk`, and all Phase 1 widgets (including `ScrollView`) are implemented and covered by headless tests. The migration gate remains **NO-GO** until the foreground Windows manual pass ([b3-manual-checklist.md](b3-manual-checklist.md)) and Linux desktop pass ([linux-parity-checklist.md](linux-parity-checklist.md)) are executed and recorded in [host-gate.md](host-gate.md).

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
