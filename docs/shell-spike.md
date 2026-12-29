# Shell Spike (B5) — Contracts and Extraction Map

**Date:** 2026-12-29  
**Status:** time-boxed spike; **live shell surface not delivered**.  
**Evidence:** source and documentation review of `X:\Projects\mako` at `bd5419d` and of this SDK workspace. Code counts are `.rs` plus `.hlsl` lines. No shell executable was built or launched, and no GPU-idle measurement was taken.

> **Post-spike closure (2026-12-29):** the Dock vertical slice was then implemented in `trymakos/mako-shell` at `b711a66` (commits `4f487b0`, `6a8f0bc`, `b711a66`). The lead re-ran the new repo's 20 tests and clippy and reviewed its evidence: a four-icon Dock runs on Windows 11 with live glass, forced fallback tiers, an IPC theme update and legacy Settings launch, and a measured 0% GPU idle (30 samples plus positive control). The two recorded caveats are that Settings is the legacy binary and recapture is triggered by startup/`refresh`/foreground changes rather than continuous tracking. Full status: that repo's `docs/b5-status.md`.

## Verdict

B5 delivered the pure contracts the shell needs and an extraction map. It did **not** produce a live shell surface.

Live glass is not a rendering unknown: the monorepo already contains the capture, DirectComposition and shader pipeline. The work is extracting that pipeline from a coupled 440-file Windows host crate and running one surface in the new architecture. That is a multi-day extraction/integration programme, not a time-boxed prototype. Do not start a generic `mako-render-gpu` from scratch; extract the proven code into `mako-shell`'s Windows compositor.

## Delivered in B5

### 1. Shell style contracts in `mako-theme`

`ThemeSpec` now carries `dock: DockStyle`, `menu_bar: MenuBarStyle`, `menu: MenuStyle` and `motion: MotionProfile`.

| Type | Fields (DIPs unless noted) | Golden Gate | macOS 10 |
| --- | --- | --- | --- |
| `DockStyle` | `surface`, `icon_size`, `max_magnification`, `magnification_radius`, `icon_gap`, `edge_gap`, `pill_padding_x`, `pill_padding_y`, `indicator_radius`, `show_indicators` | High/Balanced: `LiquidGlass`; Lite: `Frosted`; icon 48, magnification 1.75, radius 168, gap 6.5, edge gap 8, padding 15/6.5, indicator 2, indicators on | `Frosted`; icon 48, magnification 1.0, radius 168, gap 6.5, edge gap 8, padding 15/6.5, indicator 2, indicators on |
| `MenuBarStyle` | `surface`, `height`, `edge_padding`, `floating_gap` | `LiquidGlass` (Lite: `Frosted`), height 28, edge padding 10, floating gap 4 | `Frosted`, height 28, edge padding 10, floating gap 0 |
| `MenuStyle` | `surface`, `row_height`, `text_size`, `separator_height`, `corner_radius` | `LiquidGlass` (Lite: `Frosted`), row 24, text 13, separator 11, radius 14 | `Frosted`, row 24, text 13, separator 11, radius 6 |
| `MotionProfile` | `menu_open`, `dock_hover`, `dock_magnification`, `window_resize` | `POPUP_MORPH`, `CONTROL_HOVER`, `SIDEBAR_PILL`, `WINDOW_SIZE` | `CONTROL_HOVER` x3, `WINDOW_SIZE` for resize |

The geometry starts from real monorepo defaults: Dock icon 48, magnification 1.75, radius 168, icon gap 6.5, edge gap 8, pill padding 15/6.5, dot radius 2 (`DockTheme` and `DockPreferences`); menu bar height 28, edge padding 10, floating gap 4; menu row 24, text 13, separator 11. The macOS 10-specific values (1.0 magnification, no floating gap, radius 6, critically damped springs) are **initial era tokens**, not a claim that a macOS 10 shell already exists.

`ShellSurface` (`Clear`, `Frosted`, `LiquidGlass`) is the shared material selector. `QualityTier::Lite` downgrades Golden Gate shell surfaces to `Frosted`, mirroring the existing app material degradation.

**Not wired:** no renderer or animation reads these fields. They are a contract for the future compositor; current `mako-ui` animations still choose their own springs. The existing monorepo `DockTheme` holds many more glass-shader parameters (tint, edge light, blur, lens) that are intentionally left to the compositor, with `DockStyle` as the theme-facing subset.

### 2. Backdrop capability policy in `mako-core`

```rust
pub enum BackdropTier { DwmSharedVisual, DxgiFallback, WallpaperBlur }
pub struct Capabilities {
    pub dwm_shared_visual: bool,
    pub dxgi_fallback: bool,
    pub wallpaper_blur: bool,
}
```

`Capabilities::select_backdrop(quality)` applies the fallback order:

| Quality | Selection rule |
| --- | --- |
| `High` / `Balanced` | first available of `DwmSharedVisual` → `DxgiFallback` → `WallpaperBlur`; `None` if none is advertised |
| `Lite` | `WallpaperBlur` if advertised, otherwise `None`; GPU capture is never selected |

`Capabilities::NONE` represents an unprobed/incapable host. **This is policy only:** nothing in `mako-core` or `mako-platform` probes DWM/DXGI or renders a backdrop yet. A real host must populate the bits from probes; absence is all-`false`, not an assumed tier.

### 3. `mako-ipc` placement decision

**Decision:** create a pure `mako-ipc` crate as a workspace member of **`mako-sdk`**, not inside `mako-shell`. It owns the versioned NDJSON message types, framing helpers and protocol tests, mirroring the existing `shell/shell-ipc` contract (`\\.\pipe\mako-*`, newline-delimited JSON, 1,528 lines including `control.rs`). It has no OS calls and no transport.

The named-pipe (Windows) and Unix-domain-socket transport belongs to the host/shell side (`mako-shell` or a dedicated transport module), so both apps and the shell depend on `mako-ipc` without depending on each other or on Windows APIs. The existing `shell-ipc` is the reference to extract from; its per-process enums (`DockMessage`, `FinderMessage`, `SettingsMessage`, …) must be rationalised rather than copied wholesale.

**Not created in B5:** there is no live shell or IPC consumer yet to verify it against; creating a protocol crate without a consumer would be speculative. Only the placement decision is recorded.

### 4. Tests and verification

- `mako-theme`: 3 new tests (era-specific shell tokens, Lite downgrade, monorepo metric values); 7 tests total.
- `mako-core`: 4 new tests for capability selection and labels; 9 unit tests plus the 2 architecture tests.
- Full SDK workspace: **56 passed, 0 failed**; `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean.
- No new SDK tag. `mako-calculator` remains on `v0.2.0`; the monorepo was not modified.

## Closure criteria against the B5 plan

| Criterion | Status |
| --- | --- |
| Shell style contracts (`DockStyle`, `MenuBarStyle`, `MenuStyle`, `MotionProfile`) | **Delivered** as pure `mako-theme` tokens; not consumed yet |
| `Capabilities` with DWM shared visual → DXGI fallback → wallpaper blur | **Delivered as policy**; no real probe/renderer |
| Decision on where `mako-ipc` lives | **Delivered** (SDK protocol crate; transport with host/shell); crate not created |
| Extraction map for `shell-core`/ports/ui/render/ipc and `shell-compositor-win` | **Delivered** in this document |
| One real shell surface in the new architecture | **Not delivered** |
| Live glass via DComp + DWM capture | **Not delivered** |
| Working fallback tier on a real host | **Not delivered** |
| 0% GPU at idle measured | **Not measured** |
| IPC theme broadcast applied live | **Not delivered** |
| Open Settings from the shell | **Not delivered** |

**B5 is therefore not closed.** The contracts and map are useful inputs; the vertical slice remains open.

## Extraction evidence

### Repository state

- No `mako-shell` directory exists under `X:\Projects` and no GitHub repository `trymakos/mako-shell` exists (the `trymakos` repository list is `mako`, `mako-sdk`, `mako-calculator`, `sonari`). There is no target repository or workspace yet.
- `X:\Projects\mako` is at `bd5419d` with unrelated modifications under `shell/platform-windows/src/file_dialogs/`, `title_strip/` and untracked `docs/architecture-v2-design.md`; this spike did not touch it.
- The monorepo's shell is not one crate: `shell/shell-bin`, `shell/ctl-bin`, `platform-linux` and app-specific crates live beside the shell crates. Extraction must select modules, not copy `platform-windows` wholesale.

### Size

Counting `.rs` and `.hlsl` under `X:\Projects\mako\shell` (target excluded):

| Source crate | Files | Lines |
| --- | ---: | ---: |
| `shell-core` | 73 | 54,657 |
| `shell-ports` | 2 | 387 |
| `shell-ui` | 5 | 5,912 |
| `shell-render` | 4 | 1,192 |
| `shell-ipc` | 2 | 1,528 |
| `platform-windows` | 440 | 307,116 |
| **All shell code** | **670** | **449,171** |

The total also includes the other shell crates not listed separately (app bins, Finder/Notes/Settings hosts, and the rest of the workspace).

`platform-windows` alone is **68.4%** of shell code. The 16 most directly relevant glass/capture/menu files total **31,433 lines**:

| File | Lines | File | Lines |
| --- | ---: | --- | ---: |
| `dwm_capture.rs` | 4,919 | `glass_menu.rs` | 4,481 |
| `menu_glass_gpu.rs` | 3,606 | `dock_glass.rs` | 2,581 |
| `win_anim/capture.rs` | 2,538 | `menu_bar_window.rs` | 2,500 |
| `dock_capture.rs` | 2,416 | `menu_bar_controller.rs` | 2,250 |
| `menu_glass.hlsl` | 1,730 | `comp_backdrop.rs` | 1,508 |
| `live_backdrop.rs` | 894 | `dock_glass.hlsl` | 507 |
| `gpu.rs` | 466 | `glass_ink.rs` | 454 |
| `dcomp.rs` | 434 | `menu_bar_glass.hlsl` | 149 |

This set excludes the Dock model/geometry (`shell-core`, `shell-ui`), menu bar icons (975 lines), Dock name (1,040), Dock edge (570), the remaining platform-windows host code, and `shell-bin`.

### Dependency coupling (observed in the monorepo)

- `dcomp.rs` → `gpu::Gpu`, `windows` DComp/D3D11/DXGI.
- `gpu.rs` → `dock_glass::Program`, `elevation::Owned`.
- `dwm_capture.rs` → WinRT `Windows::Graphics::Capture`, `Windows::Graphics::DirectX`, `UI::Composition`, `System::DispatcherQueue`, DXGI/DWM.
- `dock_capture.rs` → `dcomp`, `dock_glass::{blob_bytes, compile}`, `dwm_capture::{StartupLatch, WakeEvent, dwm_capture_loop}`, `glass_menu::HighResTimer`, `gpu`.
- `dock_glass.rs` → `dcomp`, `dock_capture`, `glass_blur`, `gpu`, `glass_menu::gpu::GlassTile`, `launcher::docks::{Pouring, pouring_on}`.
- `menu_glass_gpu.rs` → `dcomp`, `dock_capture`, `dock_glass`, `glass_blur`, `glass_ink`, `gpu`, `menu_styler`.
- `menu_bar_window.rs` → `dcomp`, `dock_capture`, `dock_edge::full_screen_window`, D3D/DComp/DWM/Shell APIs.
- `menu_bar_controller.rs` → `app_menus`, `dcomp`, `dock_capture`, `dpi`, `ecosystem`, `glass_menu`, `glass_panels`, `menu_bar_window`, `system_shortcuts`, `system_tray`.

The Dock's core (`dock_glass.rs`) already reaches into the menu GPU tile and launcher droplet model; the menu bar is larger still because its controller straddles app menus, system tray, shortcuts and panels. Neither is a clean leaf module.

### Windows stack

`shell/platform-windows/Cargo.toml` uses **`windows` 0.101** and `windows-core` 0.101 (plus `windows-wv`/`windows-core-wv` 0.62 for webview), with Direct3D11, DirectComposition, Dxgi, DWM, Graphics::Capture and UI::Composition features. The HLSL shaders are compiled and embedded (`include_str!`/`compile`), and device-loss/fallback paths live inside this stack. The SDK today uses `windows-sys` 0.61 and has no DComp, WinRT capture, shader or GPU dependency. Extraction therefore introduces a second Windows binding stack in `shell-compositor-win`; unifying it is a separate decision, not part of this spike.

### Naming and contract notes

- The monorepo's `shell_core::MenuBarStyle` is an **enum** (`Clear`, `Frosted`, `LiquidGlass`) for the menu bar's surface mode. The new SDK `mako_theme::MenuBarStyle` is a **struct** of tokens. During extraction, rename the monorepo enum (for example `MenuBarSurfaceMode`) or map it onto `ThemeSpec.menu_bar.surface`; do not import both under one name.
- `mako_theme::DockStyle` is the theme-facing geometry subset; `shell_core::DockTheme` also carries glass/tint/edge parameters. Keep compositor parameters in the compositor or extend the theme contract deliberately.
- `MotionProfile` is data; reduced-motion handling remains the existing `MotionPreference` and host/session policy, not a theme switch.

## Candidate extraction map

| Candidate destination | Source | Notes |
| --- | --- | --- |
| `mako-shell/crates/shell-domain` | `shell-core` (73 files, 54,657 lines) | Dock/bar models, appearance, `DockTheme`, app menus, i18n; pure domain. Split or trim glass parameters as needed. |
| `mako-shell/crates/shell-ports` | `shell-ports` (2 files, 387 lines) | Boundary traits; smallest piece. |
| `mako-shell/crates/shell-ui` | `shell-ui` (5 files, 5,912 lines) + evaluate `shell-render` (4 files, 1,192 lines) | Dock/menu geometry and models; Dock renderer may belong here or in the compositor depending on the CPU/GPU split. |
| `mako-shell/crates/shell-bin` | `shell-bin` | Entry point/bootstrap; not sized in B5. |
| `mako-sdk/crates/mako-ipc` (new) | protocol part of `shell-ipc` (1,528 lines incl. `control.rs`) | Pure NDJSON/versioning/protocol types; Windows named pipes stay with the shell/host transport. Not created in B5. |
| `mako-shell/crates/shell-compositor-win` | 16 selected `platform-windows` files (31,433 lines) plus the dependency closure they need | `dcomp`, `gpu`, `dwm_capture`, `dock_capture`, `dock_glass`, `menu_glass_gpu`, `menu_bar_window`, `menu_bar_controller`, `live_backdrop`, `comp_backdrop`, `glass_blur`, `glass_ink`, HLSL; owns `windows` 0.101/WinRT/HLSL and fallback/device-loss logic. |
| `mako-sdk` `mako-theme` / `mako-core` | new B5 tokens and `Capabilities` | Shared theme/capability contracts consumed by the future compositor. |

App-specific crates in the monorepo (Finder, Settings, Notes, Calculator, Calendar, Store, etc.) and `platform-linux` are outside this first shell extraction; they stay where they are until their own migration blocks.

## Risks and unknowns

- **Extraction breadth:** Dock alone pulls `dwm_capture`, `dock_capture`, `dcomp`, `gpu`, shader compilation and shared glass-tile/launcher code. A menu-bar-first slice would pull the larger menu/controller cluster.
- **Windows stack divergence:** another `windows` 0.101/WinRT dependency tree beside the SDK's `windows-sys` 0.61; device adoption/loss, DWM availability, remote sessions and WDA_NONE behaviour must be verified on real hosts.
- **GPU idle:** CPU idle does not prove 0% GPU. Measurement needs a real GPU host, a visible settled Dock, frame counters/GPU counters and a defined settle window; none of that ran in B5.
- **Privacy/security:** capture paths must preserve `WDA_NONE`, avoid DWM injection and respect capture exclusion/privacy; existing monorepo constraints (no DWM injection, no external-process injection) must carry over.
- **IPC/theme:** protocol versioning and per-user pipe naming must be designed once a real consumer exists; current `shell-ipc` couples many per-app message types.
- **No target repo/workspace:** creating `mako-shell` and choosing how it pins `mako-sdk` (tag vs path) is a prerequisite.
- **Unrelated uncommitted monorepo changes:** `file_dialogs/`, `title_strip/` and `docs/architecture-v2-design.md` were present before B5 and were not inspected/moved; extraction must not absorb them accidentally.

## Recommended next vertical slice: Dock first

1. Create the `mako-shell` repository/workspace with `shell-domain`, `shell-ports`, `shell-ui`, `shell-bin` and `shell-compositor-win`; pin `mako-sdk` deliberately.
2. Stand up `shell-compositor-win` with the `windows` 0.101 + WinRT feature set copied from `platform-windows`; keep it separate from `mako-platform`.
3. Move the **Dock** dependency closure first: `dock_glass`, `dock_capture`, `dwm_capture`, `dcomp`, `gpu`, `glass_blur`, the Dock HLSL, `DockTheme`/Dock model. Extract the shared `GlassTile` and launcher-dock contract deliberately instead of copying `glass_menu` or the launcher wholesale.
4. Add a real capability probe feeding `Capabilities`; render with `DwmSharedVisual` → `DxgiFallback` → `WallpaperBlur` and log the selected tier. Verify at least one fallback on a real host.
5. Add `mako-ipc` + transport, broadcast a theme change to the Dock, and open Settings from the shell without restart.
6. Measure settled GPU and CPU to 0% with a documented method and host.
7. Only then extract the menu bar (`menu_bar_window`, `menu_bar_controller`, `menu_glass_gpu`, `glass_menu`, icons and tray) and extend the extraction map to the remaining shell surfaces.

**Recommended closure evidence for B5 next pass:** one Dock surface running from the new repository on Windows 11, live glass, a working fallback, a settled 0% GPU measurement, a live theme broadcast, Settings opened via IPC, and an updated extraction map. Until then, B5 remains open.
