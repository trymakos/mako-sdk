# B3d Linux Parity — Implementation Notes & Validation Checklist

**Implemented blind on Windows (2026-12-30)** — code compiles cleanly against `winit 0.30.13` and `accesskit_winit 0.34.3` contracts, and pure helpers have 5 cross-platform unit tests passing on Windows (`crates/mako-platform/tests/linux_support_tests.rs`). **Not yet compiled or executed on a real Linux machine.**

## What was implemented blind for Linux (`mako-platform`)

| Area | Files | What was wired |
| --- | --- | --- |
| **AccessKit / AT-SPI** | `src/a11y_tree.rs`, `src/linux_a11y.rs`, `src/linux_host.rs` | Shared pure `TreeUpdate` builder + action dispatcher (`Click`, `Focus`, `SetValue`, `Increment`, `Decrement`, `SetTextSelection`). Window created hidden (`with_visible(false)`), `accesskit_winit::Adapter::with_event_loop_proxy` attached, then shown (`set_visible(true)`). `EventLoop::<LinuxUserEvent>::with_user_event()` routes `InitialTreeRequested`, `ActionRequested`, and `AccessibilityDeactivated`. |
| **IME & Keyboard** | `src/linux_host.rs`, `src/linux_support.rs` | Added `ArrowLeft`, `ArrowRight`, `Home`, `End`, and `NamedKey::Space` (`" "`) to `map_winit_key`. Wired `WindowEvent::Ime` (`Enabled`, `Preedit`, `Commit`, `Disabled`), `window.set_ime_allowed`, `window.set_ime_cursor_area`, and `finish_ime_composition` on focus loss. |
| **Borderless resize** | `src/linux_host.rs`, `src/linux_support.rs` | Respects `session.resizable()` (`with_resizable`, `with_min_inner_size`), detects 6-DIP edges/corners, updates resize `CursorIcon`, and initiates native compositor drag via `window.drag_resize_window(ResizeDirection)`. Non-resizable apps no longer get marked `user_resized` on startup `Resized`. |
| **Native file dialogs** | `src/linux_support.rs`, `src/linux_host.rs` | `Command::FileDialog` invokes `zenity` (falling back to `kdialog`) with open/save mode, title, suggested name, and semicolon-split filters; delivers result or cancel (`None`) to `session.handle_file_result`. |
| **OS reduced motion** | `src/linux_support.rs`, `src/linux_host.rs` | Detects reduced motion at startup via `MAKO_REDUCED_MOTION`, `GTK_ENABLE_ANIMATIONS`, or `gsettings get org.gnome.desktop.interface enable-animations`. |
| **Idle memory trim** | `src/linux_host.rs` | Wired `IdleMemoryPolicy`: schedules one-shot cache release after 2 s idle (or on minimize), then returns to `ControlFlow::Wait` (0% CPU at rest). |

## Known Linux differences / items intentionally scoped

- **Window surface:** `softbuffer` presents opaque `XRGB` buffers (`render_xrgb`); true per-pixel transparent rounded corners and outer drop shadow on Linux remain deferred until a compositor-aware/alpha surface or GPU backend (Phase 2) is chosen.
- **Popups:** `set_external_popup` stays `false` on Linux, so context menus and submenus render inline (clamped to the window bounds).
- **File dialogs:** uses `zenity`/`kdialog` subprocesses rather than XDG Desktop Portal D-Bus directly (zero extra async D-Bus dependencies in `mako-platform`, while keeping clean fallback if neither CLI is installed).

---

## Checklist to run tomorrow on Linux

### 1. Build, lint, and tests

```bash
cd ~/Projects/mako-sdk   # adjust path on Linux
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- [ ] `cargo check --workspace --all-targets` compiles cleanly on Linux with zero warnings (`linux_a11y.rs`, `linux_host.rs`, `linux_support.rs`).
- [ ] `cargo test --workspace` passes 100% (all pure + platform tests).
- [ ] Build release validator: `cargo build --release -p mako-settings-gate`.

### 2. Live desktop smoke (Wayland and/or X11 — not only Xvfb)

Run `./target/release/mako-settings-validator` in a real desktop session and verify:

- [ ] **Window & chrome:** opens cleanly, header drag moves the window, close/minimize traffic lights work, and switching *Golden Gate* ↔ *macOS 10* and Dark ↔ Light updates live.
- [ ] **Keyboard & TextField:** `Tab`/`Shift+Tab` focus ring, `Space`/`Enter` toggle switches, `ArrowLeft/Right/Home/End` + `Ctrl+A/C/V/X` inside `Display name`, and `ScrollView` wheel scrolling (`--example scroll_gate`).
- [ ] **IME (IBus or Fcitx5):** test composition preedit, candidate popup positioning near caret, commit (no duplicates), `Esc` cancel, and focus-loss commit.
- [ ] **Borderless resize:** hover 6-DIP edges/corners → cursor changes to resize arrows; drag edges and corners → live resize respects `600×260` minimum and never snaps back after clicking controls.
- [ ] **Native file dialog:** click `Choose file…` with `zenity` (GNOME) or `kdialog` (KDE) installed → verify cancel shows `Selection cancelled.` and picking a `.txt` file shows `Selected file: …`.
- [ ] **Accessibility (AT-SPI / Orca or Accerciser):**
  - [ ] Enable screen reader / AT-SPI session bus and open `mako-settings-validator`.
  - [ ] Verify window, labels, tabs, switches, slider, text field, and `About` dialog appear in Accerciser/Orca and respond to `Click`/`Focus`/`SetValue`.
  - [ ] Confirm window visibility ordering (`with_visible(false)` → adapter → `set_visible(true)`) does not panic on either X11 or Wayland.
- [ ] **Reduced motion:** test with `MAKO_REDUCED_MOTION=1` and with GNOME animations disabled (`gsettings set org.gnome.desktop.interface enable-animations false`).
- [ ] **Idle RAM & CPU:** let the window sit idle for > 3 s after pointer leaves; verify **0.0% CPU** and check `VmRSS` before/after the 2 s `IdleMemoryPolicy` cache release (and re-run `mako-calculator`'s `scripts/measure.sh` once pinned to the new SDK).

### 3. Record results

Update [host-gate.md](host-gate.md) with the Linux distro, display server (Wayland/X11), IME framework, AT-SPI/Orca findings, and idle RSS/CPU numbers.
