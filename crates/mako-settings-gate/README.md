# mako-settings-gate

A small Phase-1 validator slice: General + Appearance panes built only with the Mako SDK.

Run it with:

```powershell
cargo run -p mako-settings-gate
```

The live `List`, `Sheet` and `Table` validator examples are separate:

```powershell
cargo run -p mako-settings-gate --example list_gate
cargo run -p mako-settings-gate --example sheet_gate
cargo run -p mako-settings-gate --example table_gate
```

What it proves today:

- `WindowScaffold` sidebar + classic button/panel/label composition, plus `inspector`/`status_bar` slots (the validator note lives in the bottom status bar; `inspector` is headless-tested).
- Composite SDK controls `Element::segmented_control` and `Element::toggle_row`.
- Live theme, color-mode and quality changes through `Command::SetTheme` / `SetColorMode` / `SetQuality`.
- General toggles and an in-memory **Display name** `TextField` keep state in memory; they do not change Windows.
- Keyboard/pointer text editing and the AccessKit tree (Window/Label/Button/TextInput + TextRun) with UIA `Invoke`, `ValuePattern` and `TextPattern` on Windows.
- Sidebar rows expose AccessKit `Tab` + selected state (`SelectionItemPattern`); selecting a tab switches panes.
- A first-class `Slider` (Dock icon size, 32–64 by 2) with keyboard steps, pointer click/drag, UIA `RangeValuePattern` and `SetValue`.
- First-class `Switch` toggles (General: Start Mako at login / Run as administrator) with role `Switch`, UIA `TogglePattern` and keyboard/pointer activation.
- Segmented controls expose each option as AccessKit `RadioButton` with selected state (`SelectionItemPattern`), and selecting an option applies its message.
- Tooltips on the general switches and Dock icon size slider (hover for buttons/switches, focus for sliders), with EN/PT help text and AccessKit descriptions.
- Menu accelerators: shortcuts on `MenuItem::action(...).shortcut(...)` (`Ctrl+N`, `Ctrl+Shift+S`, `Del`, `⌘K`) dispatch actions from the window/button menus, open or closed, without stealing Ctrl+A/C/V/X from a focused text field.
- Menu submenus: `MenuItem::submenu(id, label, items)` with chevron rows; hover or Right opens, Left/Escape closes the submenu first, Enter selects; menus containing submenus render inline and clamped to the window even on Windows. One level; verified headlessly (**107 tests**). Menus are not in the a11y tree.
- Semantic `List` (`Element::list`): selectable rows with Up/Down/Home/End, pointer/Tab focus and a `List`/`ListItem` accessibility tree; verified headlessly and live through `examples/list_gate` (UIA `List`/`ListItem` + `SelectionItemPattern`, `Select` and focus+arrow). It is not yet used by the Settings panes.
- Read-only semantic `Table` via `Element::table(id, columns, rows)`: aligned label cells with a header row; a11y exposes `Table` → `ColumnHeader`/`Row` → `Cell`; verified headlessly (**109 tests**) and live through `examples/table_gate` (UIA one `Table` with 4 children and 8 `DataItem`s for headers/rows/cells; structure only, no UIA Table/Grid pattern). No row selection, sorting or editing.
- Modal `Sheet` via `MakoApp::sheet(ctx)`: centered Popup card plus dim backdrop; focus enters the sheet and Tab stays inside, background is hidden from a11y and pointer input, and Escape, a backdrop click or the sheet's dismiss message closes it. Verified headlessly and live through `examples/sheet_gate` (UIA Dialog window, sheet-only controls, action, close/reopen and Escape), and used by the Settings **About** button: live UIA shows only `Fechar` + one dialog + title/body while open, with Close and Escape restoring the background.
- The app opts into free user resizing (`resizable`/`min_size`).
- Native file dialog from General (`Choose file…`): issues `Command::FileDialog` (open, `*.txt` filter); success and cancel update the selected-file label. Headless test covers the command and both results; live UIA opens the native dialog and cancels it (label reads “Seleção cancelada.”).

What it does **not** yet prove (blocked by the host gate `docs/host-gate.md`):

- Manual focus sessions and a physical drag at 125–200% DPI (the protocol and headless paths are tested).
- Real IME composition (Microsoft Pinyin + a third-party IME); the reducer and Win32 `WM_IME_*` host exist but still need a manual IME pass.
- Manual Narrator speech over the sidebar tabs/fields; the AccessKit `Tab`/`SelectionItemPattern`/`TextInput` tree is verified by UIAutomation.
- Selecting a file inside the live native dialog was not automated; the dialog opens/cancels from Settings and the success/cancel result path is headless-tested, so interactive file selection remains a manual check.
- Menu submenus are one level deep, their shortcuts are display-only, menus are not exposed in the a11y tree/UIA, and menus with submenus stay inline/clamped instead of using the external popup host.
- First-class `ScrollView`. `Slider`, `Switch`, `List`, `Sheet`, `Table` (read-only), menu submenus and control-attached Tooltips are first-class; segmented controls expose semantic RadioButton options. `List` is not used by the Settings panes yet (live UIA evidence comes from `examples/list_gate`); `Sheet` is used by the Settings About button and by `examples/sheet_gate`.

This is a validator slice, not the production Settings app and not a closed Phase 1.
