# Host Gate (B3) — Decision Record

**Date:** 2026-12-29  
**Scope:** decide whether `mako-platform`'s single-window layered Win32 host and the current `mako-ui` can be the host for migrated rich apps (Settings, Finder, shell windows), or whether the host must be split.  
**Method:** source and documentation review of this workspace plus the current AccessKit, Win32 IMM32, and Win32 window/dialog APIs. **No new host code was compiled or run in B3**, and no real IME, Narrator/Inspect, DWM, or file-dialog session was exercised. The verdict is therefore about readiness and next scope, not a claim that the host is technically impossible.

## Verdict

**NO-GO for migrating the shell, Settings, Finder or any app that needs editable text or accessibility today.**

**Conditional GO for keeping the layered host and extending it**, instead of splitting hosts now:

- `accesskit_windows::SubclassingAdapter` accepts a raw Win32 HWND and is compatible with `WS_EX_LAYERED`; no AccessKit style requirement or documented layered-window prohibition was found.
- IMM32 (`Win32_UI_Input_Ime`) is viable on this window; no documented `WS_EX_LAYERED` prohibition was found, but real IME behaviour on a layered window is unverified.
- `WS_THICKFRAME` + `WM_NCCALCSIZE` + custom `WM_NCHITTEST` edges can add free resize to the borderless layered window, with a manual resize loop as fallback if DWM adds a frame/shadow.
- Splitting hosts would **not** supply the missing text field, focus model, IME reducer, accessibility tree or dialogs: winit/standard windows do not provide those custom-drawn controls. The blockers are mostly SDK primitives, not `WS_EX_LAYERED`.

**Reconsider splitting** if B3a+B3b+B3c cannot deliver UIA, IME and free resize on the layered host within Phase 1, or if DWM's frame treatment breaks the custom 20 DIP shadow/rounded surface. In that case: keep the layered host as the fast path for calculator-style apps and use a standard/winit-backed host for rich apps.

## Current state (evidence in this workspace)

| Capability | What exists now | Evidence |
| --- | --- | --- |
| Text input | No text field element. Declarative elements are `WindowScaffold`, `Stack`, `Grid`, `Button`, `Label`, `Panel`, `Divider`, `Spacer`. No focus, caret, selection or edit buffer. | `crates/mako-ui/src/element.rs`, `crates/mako-ui/src/events.rs` (the `Key` enum has no Left/Right/Home/End), `crates/mako-ui/src/runtime.rs` |
| Tab/focus | No logical focus ID in `UiSession`; keyboard handling goes to popup navigation, then `MakoApp::on_key`; there is no Tab traversal or text-input routing. | `crates/mako-ui/src/input.rs`, `crates/mako-ui/src/runtime.rs` |
| IME / dead keys / AltGr | No `WM_IME_*` handling, no IMM32 feature, no composition strings. `TranslateMessage` is already called and `WM_CHAR` handles ordinary/dead-key characters; `AltGr` printable input is already kept in `win_keys.rs`. Surrogate-pair input is not composed. | `crates/mako-platform/src/win_proc.rs`, `crates/mako-platform/src/win_keys.rs`, workspace `windows-sys` features |
| Accessibility | No AccessKit dependency, no semantic tree, no UIA/AT-SPI adapter, no accessibility tests. | `crates/mako-ui/Cargo.toml`, `crates/mako-platform/Cargo.toml` |
| Free window resize | Windows window is `WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU` (no `WS_THICKFRAME`, no edge hit zones, no `WM_NCCALCSIZE`). `user_resized` is cleared by `dispatch`, and layout clamps to preferred content size. Presentation only runs in the outer message loop. | `crates/mako-platform/src/win_host.rs`, `crates/mako-platform/src/win_proc.rs`, `crates/mako-ui/src/runtime.rs`, `crates/mako-ui/src/layout.rs` |
| Native dialogs | No open/save dialog API in `mako-platform`; no `Win32_UI_Controls_Dialogs` feature. | workspace `windows-sys` features, `crates/mako-platform/src/` |
| Linux parity | `winit` + `softbuffer` renders opaque `XRGB`; no AccessKit, no AT-SPI, no separate external popups (`set_external_popup` is only enabled by the Windows host), no OS reduced-motion hook. | `crates/mako-platform/src/linux_host.rs`, `src/win_host.rs` |

The calculator is a single-window, pointer/keyboard-first app with a canonical `ContextMenu`; it does not exercise text entry, focus traversal, UIA or user resize. Its passing acceptance evidence does not validate those host capabilities.

## Feasibility findings (reviewed APIs; not yet built)

### Accessibility (AccessKit)

- Current versions: `accesskit` 0.25.2, `accesskit_windows` 0.35.3, `accesskit_unix` 0.24.2, `accesskit_winit` 0.34.3 (Rust ≥ 1.87; compatible with this workspace's Rust 1.97.1 / edition 2024).
- `accesskit_windows::SubclassingAdapter::new(HWND, activation_handler, action_handler)` installs its own WndProc for `WM_GETOBJECT` and focus notifications. It must be created after `CreateWindowExW` and **before** `ShowWindow` (it panics if the window is already visible). It re-exports a `windows` 0.62 `HWND` newtype; the existing `windows-sys` handle can be wrapped as `HWND(ptr)`.
- UIA action callbacks run off the UI thread. The host must forward `ActionRequest` through a queue and wake the UI thread (private `WM_APP` message), then dispatch on the UI thread. Action mapping: `Action::Click` → button activation; `Action::Focus` → logical focus + `SetFocus`; text will later need `Action::SetValue` / `Action::SetTextSelection`.
- Accessibility nodes need a pure semantic tree: Window root, Label (`Role::Label` + `set_value`, not `label`), Button (`Action::Click`, disabled state), stable node IDs. Do not set `selected` on a Button meant to be invokable: AccessKit's `is_invocable` excludes selected nodes.
- Bounds are physical client pixels; the 20 DIP shadow margin and DPI scale must be added. UIA provider lifecycle needs cleanup (`UiaReturnRawElementProvider` on destroy).
- Linux AT-SPI requires `accesskit_winit` + `accesskit_unix`, a restructured `EventLoop`/visible-hidden window order and a real session bus + AT-SPI bus for verification. Xvfb-only CI cannot validate it; manual Linux testing is required.
- No `Role::TextField`: text input is `Role::TextInput` + a `Role::TextRun` child with character lengths and text selection. AccessKit alone does not provide keyboard editing, caret, selection, IME or mouse caret mapping.

### Text input + IME

- The missing pieces are UI primitives: a text-edit state machine (UTF-8/Unicode insert, Backspace/Delete, caret/selection, arrows/Home/End, clipboard, Tab/Shift+Tab focus order, focus ring, mouse caret placement), a TextField element/layout/paint/hit-test, and MakoApp integration.
- For inline IME: add the `Win32_UI_Input_Ime` feature; handle `WM_IME_SETCONTEXT`, `WM_IME_STARTCOMPOSITION`, `WM_IME_COMPOSITION`, `WM_IME_ENDCOMPOSITION`; read `GCS_RESULTSTR`/`GCS_COMPSTR` with `ImmGetCompositionStringW` (byte lengths, UTF-16), keep a native candidate window, and suppress default composition UI. Use `ImmGetContext`/`ImmReleaseContext` on the UI thread; do not cache HIMC. Convert body DIPs to client pixels including the 20 DIP margin for `COMPOSITIONFORM`/`CANDIDATEFORM`.
- Keep `TranslateMessage` and `WM_CHAR` for ordinary and dead-key input; AltGr already works. Suppress app shortcuts/Tab while composing; prevent duplicate insertion from `WM_CHAR` vs `WM_IME_CHAR` vs `GCS_RESULTSTR`. Handle UTF-16 surrogate pairs; current `WM_CHAR` mapping does not compose them.
- IMM32 is a compatibility path; TSF-only or unusual third-party IMEs may differ. Microsoft Pinyin and at least one third-party IME must be tested on Windows 10/11.

### Free resize

- Add `WS_THICKFRAME`; handle `WM_NCCALCSIZE` (return 0 for sizing), `WM_GETMINMAXINFO` (minimum body + 2×20 DIP shadow), and `WM_NCHITTEST` edge/corner bands inside the rounded silhouette. Transparent corners must win over resize edges.
- The current host presents only in the outer loop, so it will not repaint during Win32's modal resize loop. `WM_SIZE` must set the new body size (client pixels / scale − 2×shadow margin) and the host must present synchronously from inside the modal loop, or use a manual resize loop. `user_resized` must persist across `dispatch`; layout must allow shrinking below preferred content size down to an explicit minimum; position clamp/right-edge anchoring must be disabled during a user drag.
- DWM may add a frame/shadow to `WS_POPUP | WS_THICKFRAME | WS_EX_LAYERED`; that is untested. If it does, use the manual resize loop to preserve the custom layered chrome.

### File dialogs

- Cheapest path: `GetOpenFileNameW`/`GetSaveFileNameW` with the `Win32_UI_Controls_Dialogs` feature; UI-thread call with no `RefCell` borrow held (the dialog runs a nested message loop). `windows-sys` 0.61 does not define `IFileOpenDialog`; the modern Common Item Dialog would require the `windows` crate or hand-written COM vtables. The legacy API covers single local file open/save, not shell folders/multi-select.

## Scope to re-open the gate

The gate re-opens when all of B3a–B3c are delivered and manually verified; B3d can follow as the Linux parity track.

### B3a — Accessibility for existing controls

- Pure semantic tree in `mako-ui` for Window/Label/Button (stable IDs, ordered children, bounds including shadow/DPI, focused node, disabled/enabled actions); headless tests inspect the `TreeUpdate` and action dispatcher.
- Windows adapter via `SubclassingAdapter` with UI-thread action queue + wake message, focus state, lifecycle cleanup, `UIA` Invoke/Focus for plain buttons; menu-opening buttons, selected sidebar rows, traffic lights and popup menus stay explicitly unexposed until their roles are designed.
- **Done when:** headless tree/action/focus tests pass; a manual Narrator/Inspect session on Windows shows Window/Label/Button and Invoke/Focus works; UIA remains alive through resize/theme/focus changes; no idle frame cost (0% at rest).
- Rough effort from API research: **2–4 engineer-days** (not measured).

### B3b — Text input, focus and IME

- Add `TextField` element + edit state machine (Unicode-safe caret/selection, Backspace/Delete, Left/Right/Home/End, Shift selection, Ctrl+A/C/V/X, Tab/Shift+Tab, focus ring, mouse focus/caret), `on_change` message path (fn pointer / full text), and headless tests.
- Add inline IME reducer and Win32 `WM_IME_*` host handling with composition display and native candidate window; handle focus loss/cancel, surrogate pairs, and AltGr/dead keys.
- AccessKit `Role::TextInput` + `TextRun` with `SetValue`/`SetTextSelection` and focus.
- **Done when:** headless editing/IME-reducer tests pass; a real Windows form slice works with keyboard, IME (Microsoft Pinyin + one third-party), clipboard, Narrator/Inspect, resize and two themes; 0% idle is preserved.
- Rough effort: **3–5+ engineer-days** for the widget/edit model plus host IME/accessibility work (not measured).

### B3c — User resize and native dialogs

- Implement persistent user body size, min-size policy, edge/corner hit zones, live `WM_SIZE` presentation (or manual loop), and `GetOpenFileNameW`/`GetSaveFileNameW` commands routed outside borrows.
- **Done when:** all edges/corners resize live without snap-back at 100/125/150/200% DPI, custom rounded/shadow chrome stays clean, dialogs open owned by the window and return/cancel cleanly, and unique headless geometry/size-persistence tests pass.
- Rough effort: **1–2 engineer-days** (not measured).

### B3d — Linux parity smoke

- Restructure `linux_host` event loop and window visibility order for `accesskit_winit`/`accesskit_unix`; enable external popup behavior or document in-window popups; provide OS reduced-motion and transparent rounded window (or formally scope Linux UI differences).
- **Done when:** a real Linux desktop smoke test (not only Xvfb) covers keyboard/text, a11y (Orca/AT-SPI if enabled), resize, alpha/rounded chrome, popup placement and reduced motion; CI only compiles the target.
- Rough effort: **1–3 engineer-days** (not measured).

## Manual verification not replaceable by headless tests

- Narrator/Inspect: roles, names, focus, Invoke, bounds after resize/DPI/theme.
- IME: Microsoft Pinyin + a third-party IME; composition/candidate placement at the caret; no duplicate result from WM_CHAR/WM_IME_CHAR; focus loss/cancel; dead keys and AltGr; Windows 10 and 11.
- Resize: live drag on every edge/corner, minimum size, no DWM double-shadow/frame, multi-monitor/DPI transitions, no snap-back after clicks/keys.
- File dialog: owned-modal, cancel/error/path, focus/IME restoration.

## Non-claims

- B3 did **not** compile or execute AccessKit, IMM32, resize, dialogs, or any UI change. All feasibility statements are source/documentation-based.
- No shell, Settings or Finder migration is approved by this gate; the calculator stays on SDK `v0.2.0`.
- B0 (recording the renderer/host/GPU/accessibility documentation changes) is still pending.

## B4 validator slice (2026-12-29)

A first Phase-1 validator slice now exists at `crates/mako-settings-gate`:

- `WindowScaffold` sidebar with **General** and **Appearance** panes, plus composite SDK controls `Element::segmented_control` and `Element::toggle_row`.
- Live theme / color-mode / quality changes through `Command::SetTheme`, `Command::SetColorMode` and `Command::SetQuality`; in-memory General toggles; EN/PT labels.
- Headless coverage: 3 tests in `crates/mako-settings-gate/tests/headless.rs`; full SDK workspace is 49 tests.

This does **not** close B4/Phase 1 and does not change the gate verdict:

- No AccessKit tree/UIA, logical focus or focus ring; keyboard-only use is not proven.
- No `TextField`, caret/selection, IME or clipboard text editing.
- No free user resize or native dialogs.
- No first-class Toggle/Slider/SegmentedControl/ScrollView/List/Table/Sheet/Tooltip, no menu submenus/accelerators, no scaffold `inspector`/`status_bar`.

The next enabling blocks remain B3a (Windows accessibility for existing controls), B3b (TextField/focus/IME) and B3c (resize/dialogs), followed by the first-class control set. No new SDK tag was cut for this partial slice; the calculator stays on `v0.2.0`.

## B3a implementation (2026-12-29)

B3a's code is now in the SDK. **The gate verdict does not change yet**: B3b (text/IME), B3c (resize/dialogs) and the manual checks below still keep rich-app migration closed.

- **Pure snapshot and focus** (`crates/mako-ui/src/a11y.rs`): root `Window`, `Label` nodes with text value, exposed `Button` nodes with `Click`/`Focus` actions, stable FNV-based node IDs, disabled state, body-DIP bounds and the focused node. Menu-opening buttons, sidebar `ListRow`s, traffic lights and popups remain unexposed as the B3a scope defined. `Tab`/`Shift+Tab` traverse exposed buttons in layout order, `Enter`/`Space` activate the focused button, and a 2 px accent focus ring is painted. Focus is pruned when its control disappears.
- **Windows adapter** (`crates/mako-platform/src/win_a11y.rs`): AccessKit 0.25.2 / `accesskit_windows` 0.35.3 `SubclassingAdapter` subclasses the raw `WS_EX_LAYERED` HWND before it is shown. The initial tree comes from `ActivationHandler`; UIA `Click`/`Focus` requests are queued on a foreign thread and posted back to the UI thread through private `WM_APP_A11Y`; bounds are converted to physical client pixels including the 20 DIP shadow margin and DPI scale. The adapter and cached tree are dropped after the message loop.
- **Presentation extraction** (`win_present.rs`): `commit_present`/`PendingPresent` moved out of the 500-line-capped `win_host.rs`; each presented frame syncs changed accessibility trees, so focus/theme/size changes that repaint also refresh UIA.
- **Headless tests** (`crates/mako-test/tests/accessibility.rs` plus the platform bounds test): four tests cover roles/names/bounds/stability, Tab cycling and focus-ring paint, Enter/Space and UIA Click/Focus plus disabled controls, and focus pruning. Full SDK workspace: **61 tests pass**, `fmt` and `clippy -D warnings` clean.
- **Live UIA smoke** (Windows 11, release `mako-settings-validator.exe`, OS locale pt-BR): an external `UIAutomationClient` saw `ControlType.Window` named `Configurações`, four `Text` labels (including `Iniciar o Mako ao entrar` and `Executar como administrador`) and two `Button`s named `Desativado`; invoking the first button changed it to `Ativado`, and the process stayed alive. This is programmatic UIA, not Narrator speech.

### Still open for B3a/B3

- The live `Focus`/`SetFocus` check could not be completed in the automated smoke: the test window could not take foreground from the browser window (`SetForegroundWindow` returned `false`); the headless Focus action passes. A user-driven Narrator/Inspect pass on a foreground window is still required.
- `ListRow` sidebar rows were deliberately absent at B3a; B4 now exposes them as `Role::Tab` with a selected state (see B4 progress below).
- IME/text input and resize/dialogs are B3b/B3c and are untouched so far.
- The calculator still pins `v0.2.0`; no new SDK tag was cut.

## B3b implementation (2026-12-29; manual IME/Narrator checks pending)

The text/focus/IME half of B3 is now implemented in the SDK. **B3/B4 remain open** because the
manual IME, Narrator and physical input checks have not all been performed.

- **TextField and editing:** `Element::text_field` renders a single-line field with background,
  border, focus caret, selection highlight and inline preedit. The edit machine is Unicode-scalar
  safe: caret/selection, Backspace/Delete, Left/Right/Home/End, Shift selection, Ctrl+A/C/V/X,
  mouse click focus/caret placement and `on_change(full text)`. Whitespace/no-newline paste is
  sanitised; focus is pruned with the control.
- **Windows input:** VK mappings for Left/Right/Home/End/Ctrl+A/X; `WM_CHAR` surrogate pairs are
  combined (non-BMP characters insert as one scalar). The host routes clipboard reads to the
  focused field and falls back to `MakoApp::on_paste` when none is focused.
- **IME:** reducer in `mako-ui/src/text_field/ime.rs` (preedit/commit/cancel/focus-loss commit);
  Win32 `WinIme` uses `ImmGetContext`/`ImmGetCompositionStringW` for `GCS_RESULTSTR`/`GCS_COMPSTR`,
  suppresses the default composition window, suppresses `WM_IME_CHAR` duplicates and positions
  inline composition and the native candidate window from the field caret in client pixels.
  Real Pinyin/third-party IME behaviour is still manual.
- **AccessKit text:** `A11yRole::{TextInput, TextRun}`, character-length runs, text selection,
  `Focus`/`SetValue`/`SetTextSelection` actions and UI-thread action routing. The UIA provider
  reports `ValuePattern` and `TextPattern`.
- **Tests:** workspace **79 tests pass**; `fmt` clean, clippy `-D warnings` clean. New suites cover
  Unicode editing/selection, clipboard/Tab order, mouse caret, IME reducer, the TextInput/TextRun
  snapshot, UIA SetValue/SetTextSelection and surrogate pairs.
- **Live checks** (release `mako-settings-validator.exe`, OS locale pt-BR):
  the Display name field appears as `ControlType.Edit` named `Digite um nome`, with
  `ValuePattern` + `TextPattern`, `IsReadOnly=False`. `ValuePattern.SetValue("Mako")` changed the
  value; a posted hit-test click plus two `WM_CHAR`s produced `MakoXY`; after `SetValue`,
  `TextPattern.DocumentRange.GetText(-1)` returned `Mako` and `DocumentRange.Select()` produced
  selection text `Mako`; the process stayed alive.
- **Still manual/pending:** Microsoft Pinyin + a third-party IME (composition/candidate placement,
  focus loss, dead keys/AltGr), Narrator speech, physical keyboard/pointer input, native clipboard
  round-trip and the 125–200% DPI drag/visual pass. B3d Linux/AT-SPI remains.

## B3c implementation (2026-12-29; manual verification pending)

The resize and native-dialog halves of B3c are now implemented; live manual verification is still open.

- **App/layout policy:** `MakoApp::resizable()` defaults to `false`; `MakoApp::min_size()` defaults to 240×160 DIPs. `SettingsGateApp` opts in at 600×260 DIPs. A user-requested size is clamped to the app minimum instead of the preferred content size, and `UiSession` keeps `user_resized` across `dispatch` and theme changes.
- **Windows host:** `WS_THICKFRAME` is added only for resizable apps. `WM_NCCALCSIZE` is handled before the `GWLP_USERDATA` early-return — otherwise the class-creation call fell through to `DefWindowProc` and left a 7 px invisible frame (observed and fixed). A 6-DIP edge/corner hit test runs inside the rounded silhouette; `WM_GETMINMAXINFO` converts the app minimum plus shadow margin and DPI; `WM_ENTERSIZEMOVE`/`WM_EXITSIZEMOVE` gate user resizing; `WM_SIZE` converts client pixels to body DIPs, updates the session and presents synchronously with a reentrancy guard. Work-area clamping and right-edge anchoring are disabled while the user owns the size.
- **Tests:** workspace **67 tests pass**; new tests cover layout min/persistence (3), Win32 hit-test/min-size/client-size conversion (3), plus the existing accessibility and idle sets.
- **Scripted host probe** (release `mako-settings-validator.exe`, Windows 11, 96 DPI): `WS_THICKFRAME` present; client rect equals window rect (668×313); `WM_NCHITTEST` gives left=10, right=11, top=12, bottom=15, centre=1; `WM_ENTERSIZEMOVE` + grow to 748×353 stays 748×353; a 100×100 request clamps to 640×300 (600×260 body + 40 shadow); after a UIA Invoke the toggle changed to `Ativado` and the size remained 640×300; the process stayed alive.
- **Native dialogs:** `Command::FileDialog(FileDialogRequest)` now expresses open/save, filter rows and an optional suggested save name. `MakoApp::on_file_result(id, Option<String>)` receives the result (`None` = cancelled), and `UiSession::handle_file_result` dispatches the app message. On Windows, `win_dialogs::show` calls `GetOpenFileNameW`/`GetSaveFileNameW` with the owner HWND, explorer/path/no-change-dir flags plus file-must-exist or overwrite-prompt, wide buffers and double-null filter lists. The host runs it from `drain_commands` with no `RefCell` borrow held. Linux currently ignores dialog requests (B3d). Tests: two command/result/cancel tests (`mako-test/tests/file_dialog.rs`) and two Win32 filter/title helper tests; workspace **71 tests**.

### Still open for B3c

- **Physical mouse drag/visual check:** only the scripted `WM_ENTERSIZEMOVE`/`SetWindowPos` path was exercised, not a real modal drag; corner drags at 100/125/150/200% DPI and DWM frame/double-shadow are unverified. CUA approval timed out, so no screenshot/manual drag was taken. A foreground human check is required before calling B3c closed.
- **Native dialogs:** the command path now runs in Settings: a live open shows the native `#32770` dialog and `WM_CLOSE` cancel returns to the app with `Seleção cancelada.`; selecting a file inside the live dialog was not automated (owner HWND/focus/error paths and DPI visual checks remain manual). Manual check pending.
- The gate remains **NO-GO** for rich-app migration until B3b, dialogs and the manual checks are complete.

## B4 progress — accessible sidebar tabs (2026-12-29)

- `ButtonRole::ListRow` buttons are now exposed as `A11yRole::Tab` / `Role::Tab` with a selected
  state instead of being omitted. `Tab`/`Shift+Tab` includes them, `Enter`/`Space` activates them,
  and UIA `SelectionItemPattern.Select` (which AccessKit maps to `Action::Click`) switches panes.
  Menu-opening buttons, traffic lights and popups remain unexposed.
- Headless coverage was updated: the Tab cycle includes the row, and the Settings validator test
  verifies `Geral`/`Aparência` selected flags plus a UIA-style click switching `General` to
  `Appearance`. Workspace: **80 tests pass**, `fmt` and `clippy -D warnings` clean.
- Live UIA (release `mako-settings-validator.exe`, OS locale pt-BR): the tree shows `TabItem`
  `Geral` (`selected=True`) and `Aparência` (`selected=False`), both with
  `SelectionItemPattern`. Calling `Select` on `Aparência` made `Geral=False` and `Aparência=True`
  and replaced the pane texts with `Tema`, `Cor`, `Qualidade`; the process stayed alive.
- **First-class Slider** (`slider.rs`, `A11yRole::Slider`): `min/max/step` quantization, track/knob
  painting, pointer click/drag, Left/Right/Up/Down/Home/End, focus ring, and AccessKit numeric
  value/min/max/step with `RangeValuePattern` plus `SetValue`/`Increment`/`Decrement`/`Focus`.
  The Settings Appearance pane uses it for Dock icon size (32–64 by 2, default 48).
  Headless tests cover keyboard bounds, pointer click/drag and the numeric a11y snapshot;
  live UIA reports `RangeValuePattern` with value 48, min 32, max 64, small/large change 2,
  `IsReadOnly=False`, `SetValue(60)` → 60 and `SetValue(32)` → 32 while the process stays alive.
  Workspace: **84 tests pass**.
- **First-class Switch/Toggle** (`switch.rs`): `Element::switch` renders a track/knob with focus,
  hover and pressed states, reuses the semantic button press/focus pipeline, and maps to
  `A11yRole::Switch` / `Role::Switch` with a toggled state (`A11ySnapshot.toggles`) and
  `Click`/`Focus` actions. `toggle_row` now composes a Label with this Switch. Headless tests
  cover keyboard (Space/Enter), pointer clicks and the switch role/toggled snapshot. Live UIA
  (`pt-BR`): both general toggles appear as `Button` with `TogglePattern` only, read
  `Off`; `Toggle()` changed Start Mako to `On` and a second `Toggle()` returned it to `Off`
  (other switch stayed `Off`), process alive. Workspace: **86 tests pass**.
- **Semantic SegmentedControl options:** `segmented_control` marks each option with a selected
  `choice` state; AccessKit exposes them as `A11yRole::RadioButton` / `Role::RadioButton` with
  toggled state and UIA `SelectionItemPattern`. `SelectionItemPattern.Select` reaches the same
  `Action::Click` path and applies the option message. Headless Settings test switches
  Golden Gate → macOS 10 through the radio a11y action and checks the swapped toggled map.
  Live UIA (pt-BR): seven `RadioButton`s with `SelectionItemPattern` — Theme
  (`Golden Gate` True / `macOS 10` False), Color (`Escuro` True / `Claro` False), Quality
  (`Alta` False / `Equilibrada` True / `Leve` False); `Select(macOS 10)` flipped only the Theme
  pair and the process stayed alive. Workspace: **87 tests pass**.
- **Tooltips:** `Button` and `Slider` accept `.tooltip(text)`. The overlay is painted above
  other content on hover/focus for buttons and switches (focus only for sliders), clamped inside
  the window; `A11ySnapshot.descriptions` carries the text and the Windows adapter maps it to
  AccessKit `description` (`UIA_FullDescriptionPropertyId`). The Settings validator attaches
  EN/PT tooltips to the two General switches and the Dock icon size slider. Headless test covers
  hover, hover-leave and focus plus the description map; workspace: **88 tests pass**.
  **Live caveat:** the legacy .NET `UIAutomationClient` used here exposes `HelpText` (which
  AccessKit maps from `placeholder`, not `description`) and has no `FullDescription` property,
  so the live FullDescription text was not read; visual overlay was not screenshot-verified
  (CUA unavailable).
- **Scaffold slots:** `WindowScaffold::inspector(el)` and `::status_bar(el)` complete the
  scaffold API (builders split into `window_scaffold.rs`). With an inspector present, the
  content row fills the column and the inspector is a non-shrinking right column; the status
  bar is a non-shrinking stretched row below content and inspector. Without slots the direct
  content layout is unchanged. Settings now shows its validator note in the bottom status bar
  (removed from both panes). Headless tests cover slot geometry, stretching, absent-slot
  behavior and accessible labels; workspace: **90 tests pass**. Live UIA (pt-BR): the note
  appears once as `ControlType.Text` in General and once in Appearance, process alive.
- **Menu accelerators:** `MenuItem::shortcut` strings now dispatch real actions through
  `ContextMenu::accelerator` (`shortcut.rs`): exact-modifier chords such as `Ctrl+N` and
  `Ctrl+Shift+S`, named keys (`Del`, `Enter`, `Esc`, arrows, `Home`/`End`, `Space`), and
  symbol chords (`⌘K`, `⇧⌘Z`). `UiSession::handle_key` checks the open popup, the scaffold
  context menu and button menus after text/slider editing and focused-button activation, then
  before `app.on_key`; a match dismisses the popup and dispatches the action. Disabled items
  never match. Headless tests cover modifiers, named keys, symbol chords, disabled items,
  button-menu shortcuts, popup dismissal and `Ctrl+A` remaining select-all in a focused
  `TextField`. Workspace: **95 tests pass**. Shortcut strings without a matching logical
  `Key` (for example function keys) are inert; menu submenus remain open.
- **Semantic List:** `Element::list(id, items, selected, on_select)` builds a vertical `List`
  stack with row ids `{id}-{key}` and `ListItemMeta` on each button. Layout resolves it as
  `ResolvedKind::List`; a11y attaches `Role::List` with `Role::ListItem` children (selected
  state, `Click`/`Focus`), and focus lookup searches the nested nodes. Up/Down/Home/End move
  focus and dispatch the target row's selection (exact modifiers only, boundary consumed);
  pointer click focuses the row; Tab reaches each row. Headless tests cover pointer, keyboard,
  nested List/ListItem structure, selected state and UIA-style actions; workspace: **99 tests
  pass**. Live UIA (`examples/list_gate`, English labels): one `ControlType.List` with three
  `ListItem` children exposing `SelectionItemPattern`; Medium was selected; `Select(Large)`
  selected Large and the label read `Selected: large`; `SetFocus(Small)` plus a posted
  `WM_KEYDOWN` Down selected Medium and the label read `Selected: medium`; process alive.
  `SendKeys` alone did not move the selection in that run (foreground delivery), the posted
  key did. The example is not used by the Settings panes.
- **Native dialog in the validator:** General now has `Choose file…`, which emits
  `Command::FileDialog` (open, `*.txt` filter); `on_file_result` sets the selected path or a
  cancelled state shown as `Selected file: …` / `Selection cancelled.`. Headless test covers
  the command, success result and cancel. Live UIA: the button's `InvokePattern` opened a
  visible `#32770` dialog titled `Escolha um arquivo para o validador` with `Edit` id 1148 and
  `Button` `Abrir` id 1; `WM_CLOSE` cancelled it, the dialog closed, the main label read
  `Seleção cancelada.`, and the process stayed alive. Selecting a file inside the live native
  dialog was not automated (DirectUI/foreground limits); that interactive path remains a
  manual check. Workspace: **100 tests pass**.
- **Modal Sheet:** `MakoApp::sheet()` returns an optional `Sheet` (width, content, dismiss
  message). `sheet_host.rs` resolves a separate Popup card (18 px padding, 12 px gap), appends
  a full-window dim backdrop plus translated card nodes after the normal frame, and records
  `SheetGeometry`; `hit_button_full`, TextField/Slider hit tests, traffic lights and Tab/focus
  traversal use only the sheet nodes while open. A click outside the card, Escape, or a sheet
  button can dispatch the dismiss message; menu accelerators and background hover/scroll are
  blocked, and the a11y snapshot exposes only sheet nodes under a `Role::Dialog` container
  (`a11y_sheet.rs`). Headless tests cover initial focus and Tab cycling, hidden background in
  a11y (background still painted under the backdrop), Escape/backdrop/button dismissal, sheet
  actions, blocked background clicks and the Dialog grouping; workspace: **104 tests pass**.
  Live UIA (`examples/sheet_gate`): with the sheet open the tree exposed only `Sheet action` /
  `Close sheet` buttons under an unnamed `Window` (AccessKit maps `Role::Dialog` to UIA Window)
  plus `Sheet dialog` / `Clicks: 0`; invoking the action showed `Clicks: 1`; `Close sheet` left
  only `Reopen sheet` and no dialog; `Reopen sheet` restored the sheet; focus + posted Escape
  returned to `Reopen sheet`; process alive. Live UIA in Settings (`Sobre`/`About`): opening
  showed only the `Fechar` button, one unnamed Dialog window and the About title/body; the
  background buttons and texts disappeared; `Fechar` and focus + posted Escape restored
  `Sobre`, the switches and the background texts and removed the dialog; process alive.
  The Settings About sheet also has a headless test for the Dialog grouping, Close and Escape.
- **Menu submenus:** `MenuItem::submenu(id, label, items)` adds a chevron row (enabled/icon
  supported; separators/actions inside reuse normal menu rows). `resolve_submenu` positions the
  panel beside its parent row and flips/clamps left when needed; `popup_paint` paints submenu
  rows. `UiSession` tracks open/hovered submenu rows via `menu_submenu.rs`: hover or ArrowRight
  opens, ArrowLeft/Escape closes the submenu before the menu, Enter activates an action, and
  Up/Down navigate submenu actions; disabled rows never open. Menus containing a submenu render
  inline even on Windows: `popup_is_external()` returns false, inline render/paint/input handle
  both panels and `win_host::maybe_show_popup` skips the floating popup; panels are clamped to
  the window. Headless tests cover keyboard selection, submenu-first Escape/Left and pointer
  hover/click; workspace: **107 tests pass**. One submenu level is navigable, submenu shortcuts
  are display-only, and menu popups are not in the a11y tree (no UIA evidence).
- **Read-only Table:** `Element::table(id, columns, rows)` builds a vertical `Stack` (id,
  column widths, 2 px row gap) of a header row and data row stacks; each cell is a `Label`
  carrying `TableCellMeta` (table id, row/col index, counts, header flag). `a11y_labels.rs`
  maps header cells to `Role::ColumnHeader` and data cells to `Role::Cell`; `a11y_tables.rs`
  groups them under a synthetic `Role::Table` node with one `Role::Row` per data row (cells
  are removed from the window root, rows live under the table); Windows maps
  Table/Row/Cell/ColumnHeader. Headless tests cover roles and nested grouping, shared column
  geometry and painted cell text; workspace: **109 tests pass**. Live UIA (`examples/table_gate`):
  one `ControlType.Table` with 4 children and 8 `DataItem` nodes carrying the header names
  (`Name`, `Value`) and cell values (`Alpha`, `1`, `Beta`, `2`); the Table exposes no UIA
  Table/Grid pattern (structure only); process alive. The Table is read-only: no row selection,
  sorting or editing.
- **Generic `ScrollView` (2026-12-30):** `Element::scroll_view(id, child)` wraps arbitrary content
  in a vertically clipped viewport (`scroll_view.rs`). `UiSession` persists per-id scroll offsets,
  clamps and prunes them on relayout, routes mouse-wheel scrolling to the innermost overflowing
  viewport, blocks pointer hits on buttons/sliders/text fields outside `scroll_clip`, culls
  off-screen nodes during paint (with `PushClip`/`PopClip` and `OverlayScrollbar`), and hides
  scrolled-out nodes from the accessibility tree while preserving 0 dirty rects at idle. Headless
  coverage: 4 tests in `crates/mako-test/tests/scroll_view.rs` plus `examples/scroll_gate`.
  This closes the remaining Phase 1 widget gap in B4.

## B3d Linux parity (blind implementation, 2026-12-30)

Implemented without a local Linux host or WSL distro; **not yet compiled or run on Linux**:

- Extracted shared pure `a11y_tree.rs` (`build_update` + `apply_action`) so Windows and Linux use
  identical semantic roles, bounds, numeric ranges, toggle states, text runs and actions.
- Added `accesskit_winit` 0.34.3 (`linux_a11y.rs`) using hidden-window creation →
  `Adapter::with_event_loop_proxy` → `set_visible(true)`, forwarding `WindowEvent`s and handling
  `InitialTreeRequested`/`ActionRequested`/`AccessibilityDeactivated`.
- Upgraded `linux_host.rs`: mapped `ArrowLeft`/`ArrowRight`/`Home`/`End`/`Space`; wired
  `WindowEvent::Ime` + `set_ime_allowed` + `set_ime_cursor_area` + focus-loss commit; respected
  `resizable()`/`min_size()` with 6-DIP edge cursors and native `drag_resize_window`; wired
  `Command::FileDialog` via `zenity`/`kdialog`; wired startup reduced-motion detection and
  `IdleMemoryPolicy` cache release.
- Added 5 cross-platform unit tests in `crates/mako-platform/tests/linux_support_tests.rs`
  covering dialog CLI args/parsing, reduced-motion parsing, resize edge detection and IME cursor
  area clamping.
- **Pending manual passes:**
  - Windows foreground check: [b3-manual-checklist.md](b3-manual-checklist.md) (Narrator, Pinyin +
    3rd-party IME, physical drag at 100–200% DPI, interactive file selection).
  - Linux desktop check: [linux-parity-checklist.md](linux-parity-checklist.md) (compile, Wayland/X11
    smoke, Orca/AT-SPI, IBus/Fcitx5 IME, resize, dialogs, idle RSS/CPU).
- **B0 documentation alignment (2026-12-30):** updated [architecture.md](architecture.md) and
  [roadmap.md](roadmap.md) to reflect the actual software CPU renderer (`fontdue` + SDF + Win32
  layered DIB / Linux `softbuffer`), extracted shell GPU compositor, and AccessKit host state.
