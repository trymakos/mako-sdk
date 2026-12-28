# Phase 0 — Faithful Mako Visuals, < 1 MB Idle RAM & Clean Git/Patch Architecture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` or `superpowers:executing-plans` to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Upgrade Phase 0 (`mako-sdk` + `mako-calculator`) so that: (1) `mako-sdk` renders faithful borderless squircle Mako visuals (Golden Gate Liquid Glass + macOS 10 Aqua) directly in-place with `< 1–2 MB` idle RAM on Windows, (2) Linux portability stays intact behind `mako-platform`, and (3) `mako-calculator/Cargo.toml` depends strictly on `mako-sdk` via Git while local development uses `.cargo/config.toml` `[patch]` with zero temporary `path` hacks.

**Architecture:** Replace the triple-buffered `tiny-skia` + `softbuffer` + `winit` Windows path with an in-place premultiplied-BGRA SDF rasterizer (`mako-render-cpu`, `#![forbid(unsafe_code)]`) paired on Windows with a lean `WS_EX_LAYERED` Win32 host (`mako-platform::win_layered`, zero `winit`/`OleInitialize`/`D3D11`, `WDA_NONE`, `UpdateLayeredWindowIndirect`, `IdleMemoryPolicy` dropping the DIB + font bytes after 2 s idle + `SetProcessWorkingSetSize` / `HeapOptimizeResources`), while preserving the `winit` + `softbuffer` backend under `#[cfg(not(windows))]`. Upgrade `mako-theme` and `mako-ui` with Mako's exact Golden Gate tokens, integrated 20 DIP drop shadow, interactive SDF traffic lights (Close/Minimize/Zoom), draggable caption hit-zone, specular button/body rims, and faithful macOS 10 Aqua chrome.

**Tech Stack:** Rust 2024 (`rustc 1.97`), `taffy 0.17`, `fontdue 0.9.5`, `windows-sys 0.61` (Windows host only, minimal GDI/User32/Memory features), `winit 0.30` + `softbuffer 0.4.8` (Linux only), `arboard 3.7` (text-only), `mako-test`.

**Spec:**
- [mako/docs/architecture-v2-design.md](file:///x:/Projects/mako/docs/architecture-v2-design.md)
- [mako-sdk/docs/architecture.md](file:///x:/Projects/mako-sdk/docs/architecture.md)
- [mako-sdk/docs/theme-system.md](file:///x:/Projects/mako-sdk/docs/theme-system.md)
- [mako-calculator/docs/spec.md](file:///x:/Projects/mako-calculator/docs/spec.md)

## Global Constraints

- **Max 500 lines per `.rs` file** across both repositories (enforced by `architecture_rules.rs`).
- **`#![forbid(unsafe_code)]`** in `mako-core`, `mako-theme`, `mako-ui`, `mako-render-cpu`, `mako-test`, `calc-core`, and `calc-app`. FFI is strictly isolated inside `mako-platform`'s Windows backend with `// SAFETY:` comments.
- **No forbidden dependencies in `mako-calculator`:** zero direct `windows`, `windows-sys`, `winapi`, `wayland-client`, `x11rb`, `wgpu`, `tiny-skia`, `softbuffer`, or `winit`.
- **Clean Git dependency architecture:** `mako-calculator/Cargo.toml` references `mako-sdk` solely via `git = "https://github.com/trymakos/mako-sdk.git", branch = "main"`. Local sibling overrides live exclusively in gitignored `.cargo/config.toml` (`[patch]`).
- **Windows constraints:** `WDA_NONE`, zero DWM injection, zero D3D11/WinRT/OLE initialization in lightweight apps, Per-Monitor v2 DPI awareness, 0% CPU at idle, target **< 2 MB idle Working Set** after the 2 s idle release.
- **Zero hardcoded user-facing strings** in `mako-calculator`.
- **TDD Iron Law:** Every task writes a failing test first, verifies it fails for the expected reason, implements minimal code to pass, and runs the full workspace suite + `cargo clippy --workspace --all-targets -- -D warnings`.

## Review Focus

1. **Stale Win32 `HRGN` clipping on mode/sidebar expansion:** Expanding Basic (`232 DIP`) to Scientific (`592 DIP`) or opening the History sidebar (`+228 DIP`) must clear any OS-attached window region before `UpdateLayeredWindowIndirect` so expanded keys are never clipped. (Pinned in Task 4 + Task 5 tests.)
2. **Idle release race during pointer/keyboard wake-up:** Releasing the DIB and font bytes after 2 s idle must cleanly reallocate on the very next paint/input without black frames or stale dirty rects. (Pinned in Task 3 + Task 4 tests.)
3. **Window drag vs. interactive control hit-test:** Clicking a traffic light (Close/Minimize) or toolbar button in the header must trigger the control instead of dragging the window (`HTCAPTION`), while empty header space drags the window smoothly. (Pinned in Task 2 + Task 4 tests.)
4. **Window resize when switching Golden Gate ↔ macOS 10:** Switching between borderless Golden Gate (`separate_titlebar = false`, floating sidebar margin `8 DIP`, `pad = 12 DIP`, `key = 46 DIP`) and macOS 10 (`separate_titlebar = true`, edge-docked sidebar `margin = 0`) must resize the window and keep zero buttons clipped. (Pinned in Task 1 + Task 2 + Task 5 tests.)
5. **Clean Git resolution without `.cargo/config.toml`:** `mako-calculator` must resolve and pass `cargo test --workspace` both when cloned standalone (fetching `mako-sdk` from GitHub) and when using `.cargo/config.toml` `[patch]`. (Pinned in Task 6 verification.)

---

### Task 1: Faithful Golden Gate & macOS 10 Tokens in `mako-theme`

**Files:**
- Modify: `x:/Projects/mako-sdk/crates/mako-theme/src/lib.rs`
- Modify: `x:/Projects/mako-sdk/crates/mako-theme/src/golden_gate.rs`
- Modify: `x:/Projects/mako-sdk/crates/mako-theme/src/macos_10.rs`

**Interfaces:**
- Consumes: `mako_core::{Color, ColorMode, Edges, QualityTier, ThemeId}`
- Produces:
  - `ChromeLayout`: adds `window_radius: f32` (`26.0` Golden Gate, `10.0` macOS 10), `shadow_margin: f32` (`20.0`), `borderless: bool` (`true`), `header_height: f32` (`38.0` Golden Gate integrated header, `28.0` macOS 10 separate titlebar), `show_display_box: bool` (`false` Golden Gate clean body, `true` macOS 10 recessed LCD).
  - `Palette`: adds `spec_top: Color`, `spec_bottom: Color`, `traffic_close: Color`, `traffic_minimize: Color`, `traffic_zoom: Color`, `traffic_inactive: Color`, `operator_bg/hover/pressed`, exact Golden Gate Dark (`#1C1C1E` body, `#2A2A2C` sidebar, `#3B3B3F` digits, `#5A5A5E` utility, `#FF9F0A` operator, `0x30_FFFFFF`/`0x14_FFFFFF` specular rim) & Light (`#FBFBFB` body, `#EEEEF0` sidebar, `#FFFFFF` digits, `#D9D9D9` utility, `#FF9500` operator).
  - `ButtonRole`: adds `Scientific` alongside `Primary`, `Secondary`, `Subtle`, `Toolbar`.

- [ ] **Step 1: Write failing tests in `mako-theme/src/lib.rs`**
  - `golden_gate_dark_matches_canonical_mako_tokens`: asserts `window_bg == Color::rgb(0x1C, 0x1C, 0x1E)`, `accent == Color::rgb(0xFF, 0x9F, 0x0A)`, `chrome.window_radius == 26.0`, `chrome.shadow_margin == 20.0`, `chrome.sidebar_radius == 18.0`, `!chrome.show_display_box`, `hints.keypad_button_radius == 23.0`.
  - `macos10_uses_separate_titlebar_and_recessed_display`: asserts `chrome.separate_titlebar`, `chrome.show_display_box`, `chrome.sidebar_outer_margin == Edges::ZERO`, `chrome.window_radius < 14.0`, `hints.glossy_gradient`.

- [ ] **Step 2: Run `cargo test -p mako-theme` to verify RED**
  - Expected: FAIL (fields/values do not exist yet).

- [ ] **Step 3: Update `mako-theme/src/{lib.rs, golden_gate.rs, macos_10.rs}`**
  - Port the exact Golden Gate Light/Dark palette from `mako/crates/mako-ui/src/tokens.rs` + `calculator/scene.rs`, and calibrate macOS 10 Aqua Light/Dark tokens with brushed titlebar, recessed `#ECF2DE` LCD, and glossy Aqua gradients.

- [ ] **Step 4: Run `cargo test -p mako-theme` to verify GREEN**
  - Expected: PASS (all `mako-theme` tests pass).

---

### Task 2: Borderless Squircle Chrome, Interactive Traffic Lights & Caption Hit-Zones in `mako-ui`

**Files:**
- Modify: `x:/Projects/mako-sdk/crates/mako-ui/src/element.rs`
- Modify: `x:/Projects/mako-sdk/crates/mako-ui/src/resolved.rs`
- Modify: `x:/Projects/mako-sdk/crates/mako-ui/src/layout.rs`
- Modify: `x:/Projects/mako-sdk/crates/mako-ui/src/paint.rs`
- Modify: `x:/Projects/mako-sdk/crates/mako-ui/src/paint_build.rs`
- Modify: `x:/Projects/mako-sdk/crates/mako-ui/src/runtime.rs`

**Interfaces:**
- Consumes: Task 1 `ThemeSpec`, `ChromeLayout`, `Palette`, `ButtonRole::Scientific`
- Produces:
  - `Command::Minimize` (in addition to `Quit`, `SetClipboard`, `RequestPaste`, `SetTheme`, `SetColorMode`, `SetQuality`).
  - `HitZone`: `Transparent`, `Caption`, `Client` (returned by `UiSession::hit_zone(Point)` so Win32 `WM_NCHITTEST` supports rounded corner click-through and dragging empty header space without breaking clicks on traffic lights or toolbar buttons).
  - `PaintCmd::WindowBodyShadow { body: Rect, radius: f32, body_color: Color, spec_top: Color, spec_bottom: Color, active: bool, dark: bool }` and `PaintCmd::TrafficLight { rect: Rect, color: Color, border: Color, glyph: Option<TrafficGlyph> }`.
  - Automatic interactive traffic lights inside `WindowScaffold` (both Golden Gate integrated header and macOS 10 separate titlebar): clicking Close emits `Command::Quit`, clicking Minimize emits `Command::Minimize`, hovering reveals glyphs (`×`, `−`).
  - Optional `DisplayBox` style behavior (`SurfaceRole::Inset` omits background box when `!theme.chrome.show_display_box`, preserving Golden Gate's borderless display look while showing the recessed LCD box in macOS 10).

- [ ] **Step 1: Write failing tests in `mako-ui`**
  - `traffic_lights_emit_quit_and_minimize_without_triggering_caption`: asserts `hit_zone` over close/minimize dots is `HitZone::Client`, clicking close yields `Command::Quit`, clicking minimize yields `Command::Minimize`, and empty header space yields `HitZone::Caption`.
  - `outside_rounded_squircle_hit_zone_is_transparent`: asserts corners outside `window_radius = 26.0` return `HitZone::Transparent`.
  - `window_scaffold_golden_gate_vs_macos10_body_and_sidebar_geometry`: asserts Golden Gate places sidebar with `8 DIP` floating inset and radius `18`, while macOS 10 places separate titlebar above edge-docked sidebar.

- [ ] **Step 2: Run `cargo test -p mako-ui` to verify RED**
  - Expected: FAIL (`HitZone`, `Command::Minimize`, traffic light interactions missing).

- [ ] **Step 3: Implement borderless chrome, traffic lights, `HitZone`, and specular paint commands in `mako-ui`**
  - Keep every modified file strictly `<= 500` lines; split helper logic cleanly if any file approaches 420 lines.

- [ ] **Step 4: Run `cargo test -p mako-ui` to verify GREEN**
  - Expected: PASS.

---

### Task 3: Zero-Copy In-Place SDF `mako-render-cpu` + Idle Font/Cache Release

**Files:**
- Modify: `x:/Projects/mako-sdk/Cargo.toml` (remove `tiny-skia` from workspace deps!)
- Modify: `x:/Projects/mako-sdk/crates/mako-render-cpu/Cargo.toml` (depends only on `mako-core`, `mako-ui`, `fontdue`)
- Create: `x:/Projects/mako-sdk/crates/mako-render-cpu/src/sdf.rs` (`rounded_rect_sdf`, `integrated_shadow_alpha`, premul BGRA blending, specular rim stroke)
- Modify: `x:/Projects/mako-sdk/crates/mako-render-cpu/src/text.rs` (`LazyFontCache::release_idle(&mut self)` frees both `Font` bytes and glyph cache back to 0 bytes; reloads lazily on next draw)
- Modify: `x:/Projects/mako-sdk/crates/mako-render-cpu/src/lib.rs` (`CpuRenderer::render_into_bgra(&mut self, pixels: &mut [u32], width_px: u32, height_px: u32, origin: Point, list: &PaintList, dirty_rects: &[Rect], scale: f32, active: bool)` + `CpuRenderer::release_idle_caches(&mut self)` + compatibility `render_to_xrgb` helper for Linux `softbuffer`)

**Interfaces:**
- Consumes: Task 2 `PaintList`, `PaintCmd::WindowBodyShadow`, `PaintCmd::TrafficLight`
- Produces:
  - `CpuRenderer::render_into_bgra(...)`: paints **directly in-place** into a premultiplied BGRA `&mut [u32]` (such as a Win32 `DibSurface` with zero duplicate `Pixmap` or `Vec<u32>`).
  - `CpuRenderer::release_idle_caches(&mut self)`: drops font bytes and rasterized glyphs so idle RAM drops to minimum; next `render_into_bgra` transparently reloads on demand.

- [ ] **Step 1: Write failing tests in `mako-render-cpu`**
  - `renders_squircle_shadow_and_body_in_place_bgra`: renders `WindowBodyShadow` directly into a caller-owned `Vec<u32>`, asserts center pixel is opaque premul `#1C1C1E`, pixel outside body in shadow margin has smooth non-zero shadow alpha (`0 < a < 255`), and far corner is transparent (`0`).
  - `release_idle_caches_drops_font_and_reloads_cleanly_on_next_draw`: draws text, asserts cache populated, calls `release_idle_caches()`, asserts font + glyph cache empty, draws text again and asserts non-zero glyph coverage.

- [ ] **Step 2: Run `cargo test -p mako-render-cpu` to verify RED**
  - Expected: FAIL (`render_into_bgra`, `release_idle_caches` missing).

- [ ] **Step 3: Implement `sdf.rs`, `text.rs`, and in-place `CpuRenderer`**
  - Port the analytic `rounded_rect_sdf`, `integrated_shadow_alpha`, specular hairline stroke, linear gradient fill, traffic light SDF + crisp glyphs (`×`, `−`), and direct BGRA premultiplied blending (`#![forbid(unsafe_code)]`, zero `tiny-skia`).

- [ ] **Step 4: Run `cargo test -p mako-render-cpu` to verify GREEN**
  - Expected: PASS.

---

### Task 4: Ultra-Light Windows `WS_EX_LAYERED` Host (< 1 MB Idle) & Linux Backend in `mako-platform`

**Files:**
- Modify: `x:/Projects/mako-sdk/Cargo.toml` (add minimal `windows-sys = "0.61"` target-specific dep; scope `winit` + `softbuffer` to `cfg(not(windows))`)
- Modify: `x:/Projects/mako-sdk/crates/mako-platform/Cargo.toml`
- Create: `x:/Projects/mako-sdk/crates/mako-platform/src/idle_policy.rs` (`#![forbid(unsafe_code)]` pure `IdleMemoryPolicy` with `STARTUP_TRIM_DELAY = 500ms`, `IDLE_RELEASE_DELAY = 2000ms`, unit-tested)
- Create: `x:/Projects/mako-sdk/crates/mako-platform/src/win_dib.rs` (RAII `DibSurface` over `CreateDIBSection` + `clear_window_region` + `trim_working_set` / `optimize_heaps`)
- Create: `x:/Projects/mako-sdk/crates/mako-platform/src/win_host.rs` (zero-`winit`, zero-`OleInitialize`, zero-`D3D11` layered window host using `WS_EX_LAYERED`, `WDA_NONE`, `UpdateLayeredWindowIndirect` with dirty `RECT`, `WM_NCHITTEST` via `UiSession::hit_zone`, `WM_RBUTTONDOWN` → canonical `ContextMenu`, `IdleMemoryPolicy` dropping DIB + calling `renderer.release_idle_caches()` + trimming working set after 2 s idle or minimize, `MsgWaitForMultipleObjectsEx` / `GetMessageW` 0% CPU idle)
- Create: `x:/Projects/mako-sdk/crates/mako-platform/src/win_keys.rs` (Win32 VK/WM_CHAR + clipboard via `OpenClipboard`/`GetClipboardData`/`SetClipboardData` — eliminating `arboard` on Windows too if desired, or keeping lightweight clipboard)
- Create: `x:/Projects/mako-sdk/crates/mako-platform/src/linux_host.rs` (`#[cfg(not(windows))]` `winit` + `softbuffer` + `arboard` host preserving Linux support)
- Modify: `x:/Projects/mako-sdk/crates/mako-platform/src/lib.rs` (dispatches to `win_host` on Windows and `linux_host` on Linux behind the exact same `run_app(app, config)` signature)

**Interfaces:**
- Consumes: Task 2 `UiSession`, `HitZone`, `Command::Minimize`; Task 3 `CpuRenderer::render_into_bgra`, `release_idle_caches`
- Produces: `mako_platform::{RunConfig, run_app}` (unchanged public API for apps!)

- [ ] **Step 1: Write failing tests for `IdleMemoryPolicy` in `mako-platform/src/idle_policy.rs`**
  - `startup_trim_fires_once_after_500ms`: asserts `should_startup_trim` false at 499 ms, true at 500 ms, false after marking done.
  - `idle_release_drops_dib_after_2s_or_immediately_on_minimize`: asserts `should_release_dib` false at 1999 ms, true at 2000 ms, and immediately true when `minimized = true`.
  - `next_deadline_is_none_once_trimmed_and_released`: proves the message loop blocks indefinitely in `GetMessageW` (0% CPU idle!).

- [ ] **Step 2: Run `cargo test -p mako-platform` to verify RED**
  - Expected: FAIL (`idle_policy` module missing).

- [ ] **Step 3: Implement `idle_policy.rs`, `win_dib.rs`, `win_keys.rs`, `win_host.rs`, `linux_host.rs`, and `lib.rs`**
  - Ensure every `unsafe` block has a crisp `// SAFETY:` comment and every file stays strictly `<= 500` lines.

- [ ] **Step 4: Run full `mako-sdk` checks (`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`)**
  - Expected: 0 warnings, all tests including `architecture_rules` PASS.

- [ ] **Step 5: Commit and push `mako-sdk` to `origin/main`**
  - Commit Phase 0 of `mako-sdk` cleanly and push to `https://github.com/trymakos/mako-sdk.git` (`main`) so `mako-calculator` can depend on it strictly via Git with zero `path` hacks.

---

### Task 5: Upgrade `mako-calculator` to Faithful Mako Golden Gate Visuals & Layout

**Files:**
- Modify: `x:/Projects/mako-calculator/crates/calc-app/src/app.rs`
- Modify: `x:/Projects/mako-calculator/crates/calc-app/src/keypad.rs`
- Modify: `x:/Projects/mako-calculator/crates/calc-app/src/i18n.rs`
- Modify: `x:/Projects/mako-calculator/crates/calc-app/tests/headless_pilot.rs`

**Interfaces:**
- Consumes: Task 1–4 `mako-sdk` (`ButtonRole::Scientific`, `WindowScaffold` with integrated traffic lights, `ThemeId::GoldenGate` / `MacOs10`, `mako-test`)
- Produces: Faithful Mako Calculator UI (`46 × 46 DIP` circular keys with `gap = 8 DIP` matching `BASIC_WIDTH_DIP = 232 DIP`, compact icon/pill header controls next to traffic lights, borderless clean display in Golden Gate / recessed LCD in macOS 10, floating 18 DIP History sidebar in Golden Gate / edge-docked sidebar + separate titlebar in macOS 10, canonical `ContextMenu`).

- [ ] **Step 1: Add failing headless tests in `crates/calc-app/tests/headless_pilot.rs`**
  - `basic_golden_gate_matches_mako_compact_proportions`: asserts `window_size().width` in Golden Gate Basic mode is `<= 250.0` (matching Mako's sleek `232 DIP` body!) and circular keys are `46 × 46`.
  - `traffic_lights_close_and_minimize_calculator`: clicks close/minimize traffic lights in `TestHarness` and verifies `Command::Quit` and `Command::Minimize`.
  - `header_empty_space_is_draggable_caption`: asserts `hit_zone` over empty header is `HitZone::Caption` while buttons remain `HitZone::Client`.

- [ ] **Step 2: Run `cargo test --workspace` in `mako-calculator` to verify RED**
  - Expected: FAIL (proportions still wide 62px keys, traffic light interactions not yet verified).

- [ ] **Step 3: Update `calc-app/src/{app.rs, keypad.rs, i18n.rs}`**
  - Align key dimensions (`46 × 46` Basic, `50 × 44` Scientific), `ButtonRole::Scientific`, compact circular header triggers, and clean Golden Gate display vs. macOS 10 recessed LCD.

- [ ] **Step 4: Run `cargo test --workspace` in `mako-calculator` to verify GREEN**
  - Expected: All tests in `calc-core`, `calc-app`, `headless_pilot`, and `architecture_rules` PASS.

---

### Task 6: Restore Clean Git + `[patch]` Dependency Architecture & Measure Real Idle RAM

**Files:**
- Modify: `x:/Projects/mako-calculator/Cargo.toml` (restore `git = "https://github.com/trymakos/mako-sdk.git", branch = "main"` — zero `path` entries!)
- Create: `x:/Projects/mako-calculator/.cargo/config.toml` (gitignored local `[patch]` override matching `.cargo/config.toml.example`)
- Modify: `x:/Projects/mako-calculator/crates/calc-core/tests/architecture_rules.rs` (add `no_relative_sdk_path_in_cargo_toml` test so a relative `../mako-sdk` path can NEVER sneak back into `Cargo.toml`!)

- [ ] **Step 1: Add failing rule test `no_relative_sdk_path_in_cargo_toml` in `architecture_rules.rs`**
  - Asserts `Cargo.toml` does not contain `../mako-sdk`.

- [ ] **Step 2: Run `cargo test -p calc-core --test architecture_rules` to verify RED**
  - Expected: FAIL (catches the temporary `path = "../mako-sdk/..."` currently in `Cargo.toml`!).

- [ ] **Step 3: Restore `git = "https://github.com/trymakos/mako-sdk.git", branch = "main"` in `Cargo.toml` and restore local `.cargo/config.toml` `[patch]`**

- [ ] **Step 4: Verify BOTH modes cleanly (fresh verification per `verification-before-completion`):**
  - Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` **with** `.cargo/config.toml` (`[patch]` mode) → PASS.
  - Temporarily move `.cargo/config.toml` aside and run `cargo test --workspace` (**pure GitHub mode**, proving standalone clone & CI work!) → PASS, then restore `.cargo/config.toml`.
  - Build `cargo build --release`, launch `target\release\mako-calculator.exe` briefly, wait `3.5s` for `IdleMemoryPolicy` to drop DIB + trim working set, record exact **WorkingSet (MB)** and **binary size (KB)**, and close the process cleanly.

- [ ] **Step 5: Commit and push `mako-calculator` to `origin/main` (only after user confirmation if requested)**
