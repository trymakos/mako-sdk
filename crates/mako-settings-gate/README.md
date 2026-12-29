# mako-settings-gate

A small Phase-1 validator slice: General + Appearance panes built only with the Mako SDK.

Run it with:

```powershell
cargo run -p mako-settings-gate
```

What it proves today:

- `WindowScaffold` sidebar + classic button/panel/label composition.
- Composite SDK controls `Element::segmented_control` and `Element::toggle_row`.
- Live theme, color-mode and quality changes through `Command::SetTheme` / `SetColorMode` / `SetQuality`.
- General toggles keep state in memory; they do not change Windows.

What it does **not** yet prove (blocked by the host gate `docs/host-gate.md`):

- Screen-reader/keyboard-only use: no AccessKit tree, focus model or focus ring yet.
- Editable text/IME: no `TextField`, caret/selection or IME.
- Free user resizing and native dialogs.
- First-class Toggle/Slider/Segmented/ScrollView/List/Table/Sheet widgets; the two controls here are composite helpers over buttons.

This is a validator slice, not the production Settings app and not a closed Phase 1.
