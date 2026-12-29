# Roadmap — mako-sdk

The SDK evolves **driven by real consumers** (never built in a vacuum).

> **Host gate (B3, 2026-12-29):** NO-GO for migrating the shell/Settings/Finder until the input, accessibility, resize and dialog prerequisites in [host-gate.md](host-gate.md) are delivered. The layered Windows host remains the conditional choice; see the record for the reopen criteria.

> **Shell spike (B5, 2026-12-29):** after the pure contracts and `Capabilities` policy, the first live Dock slice was implemented in `trymakos/mako-shell` at `b711a66`: live glass, forced DWM/DXGI/wallpaper tiers, IPC theme updates, legacy Settings launch, and measured 0% GPU idle. Caveats: Settings is still the legacy binary and recapture is startup/`refresh`/foreground-driven. See [shell-spike.md](shell-spike.md) and that repo's `docs/b5-status.md`; the full Dock feature set and new Settings remain future extraction work.

## Phase 0 — Minimal Core (Pilot: `mako-calculator`)
- [ ] Initialize Cargo workspace (`edition = "2024"`, `resolver = "3"`).
- [ ] `mako-core`: `QualityTier`, `MotionPreference`, `ThemeId`, `Locale`, and the clock helper; i18n catalogs live in each app.
- [ ] `mako-theme`: `ThemeSpec` with **2 contrasting themes** (*Golden Gate* and *macOS 10*).
- [ ] `mako-ui`: `MakoApp` (MVU), `taffy` layout, lazy text, minimal widgets (`Stack`, `Grid`, `Button`, `Label`, `Panel`, `ContextMenu`), and layout-driven window resizing.
- [ ] `mako-render-cpu`: `tiny-skia` + `softbuffer` dirty-rect backend with 0% CPU at idle.
- [ ] `mako-platform`: `winit` host (Windows 10/11 + Linux) + `accesskit`.
- [ ] `mako-test`: headless runner to click, type, resize, and inspect `ContextMenu`.
- [ ] **Exit criteria:** `mako-calculator` running on Win10/Win11/Linux, **< 20 MB RAM**, live theme switching, 100% of pilot flows covered by `mako-test`.

## Phase 1 — Full `WindowScaffold` (Validator: `mako-settings` / `mako-notes`)

> **Partial validator (B4, 2026-12-29):** `crates/mako-settings-gate` provides General + Appearance with composite controls and live theme/quality changes; it is not a closed Phase 1 (AccessKit, text/IME, resize/dialogs and more widgets remain; see [host-gate.md](host-gate.md)).
- [ ] Complete `WindowScaffold` (`sidebar`, `toolbar`, `inspector`, `status_bar`) with structural `ChromeLayout` switching between *Golden Gate* and *macOS 10*.
- [ ] Form & list widgets: `TextField`, `Toggle`, `Slider`, `SegmentedControl`, virtualized `ScrollView`, `Sheet`.
- [ ] Lightweight Live Apply IPC (Named Pipe on Windows / Unix Domain Socket on Linux).

## Phase 2 — GPU, Real Glass & `mako-shell` Support
- [ ] `mako-glass`: port clean optical math and springs from `tidal-glass`.
- [ ] `mako-render-gpu`: DirectComposition/D3D11 (Win10/11) + `wgpu`/Wayland (Linux) with 0% GPU at idle.
- [x] Shell style contracts in `mako-theme` (`DockStyle`, `MenuBarStyle`, `MenuStyle`, `MotionProfile`) - tokens only; not yet consumed by a renderer (B5).
- [x] First shell surface in `mako-shell` with live glass and fallback, measured 0% GPU idle, IPC theme broadcast and Settings launch (Dock slice at `b711a66`; Settings launch uses the legacy binary and recapture is foreground/`refresh`-driven; see [shell-spike.md](shell-spike.md)).
