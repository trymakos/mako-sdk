# B3 Manual Verification Checklist — Windows

Use this checklist in a **foreground Windows session** to close the remaining manual items of the B3 host gate (`B3a`, `B3b`, `B3c`).

## Build & launch

```powershell
cd X:\Projects\mako-sdk
cargo build --release -p mako-settings-gate
.\target\release\mako-settings-validator.exe
```

Optional standalone widget gates:

```powershell
cargo run --release -p mako-settings-gate --example scroll_gate
cargo run --release -p mako-settings-gate --example list_gate
cargo run --release -p mako-settings-gate --example sheet_gate
cargo run --release -p mako-settings-gate --example table_gate
```

---

## 1. Accessibility — Narrator & Inspect (`B3a` / `B4`)

- [ ] Start **Narrator** (`Win+Ctrl+Enter`) and click the validator window to focus it.
- [ ] Press `Tab` / `Shift+Tab` through sidebar tabs (`General`/`Appearance`), switches, `Display name` text field, `Choose file…`, `About`, slider (`Dock icon size`), and segmented radio buttons.
- [ ] Confirm Narrator speaks the role, name, and state (e.g., tab selected, switch on/off, slider value 32–64, radio selected) and shows a clear 2 px focus ring.
- [ ] Activate a switch with `Space`/`Enter` and switch tabs via `Enter`/`Space` or Narrator invoke; confirm focus stays intact.
- [ ] Open the `About` sheet and verify Narrator stays trapped inside the sheet dialog until closed (`Esc` or `Close`), then returns cleanly to the main window.
- [ ] Open **Inspect.exe** (or Accessibility Insights) and verify bounding boxes line up with controls before and after resizing and switching themes (*Golden Gate* ↔ *macOS 10*).

## 2. Text input & IME (`B3b`)

- [ ] Focus `Display name` and type ASCII, accented Latin (`é`, `ã`, `ç`), dead keys, and **AltGr** characters (e.g. `/` or `°` on ABNT2).
- [ ] Test selection and clipboard: `Shift+Left/Right`, `Home`/`End`, `Ctrl+A`, `Ctrl+C`, `Ctrl+X`, `Ctrl+V` (including pasting text with newlines — must stay single-line).
- [ ] Switch keyboard layout to **Microsoft Pinyin** (or Japanese IME):
  - [ ] Type a composition string and confirm inline preedit renders inside the field and the native candidate list appears near the caret (not at screen `(0, 0)`).
  - [ ] Commit a candidate and confirm it inserts **once** (no duplicate from `WM_CHAR`/`WM_IME_CHAR`).
  - [ ] Start a composition and press `Esc` to cancel; confirm preedit clears without corrupting the committed text.
  - [ ] Start a composition and click another control or switch windows; confirm composition commits/cancels cleanly without leaving stuck preedit.
- [ ] Repeat the composition/commit/cancel check with **one third-party IME** (if installed).

## 3. Physical free resize & DPI (`B3c`)

- [ ] Drag every edge (left, right, top, bottom) and every corner (TL, TR, BL, BR) with the physical mouse:
  - [ ] Window repaints live during the drag without flicker or snap-back when released.
  - [ ] Shrinking stops cleanly at the app minimum (`600×260` DIPs).
  - [ ] Clicking controls or switching themes (*Golden Gate* ↔ *macOS 10*) keeps the user-chosen size (no snap-back).
  - [ ] Rounded corners and custom 20 DIP shadow stay clean (no extra DWM border or double shadow).
- [ ] Repeat the drag + visual check at **100%, 125%, 150%, and 200% DPI** (or across monitors with different scale factors).
- [ ] Check **hover tooltips** on the two General switches and the Dock icon size slider (clean placement, clamped inside window).

## 4. Native file dialog (`B3c`)

- [ ] Click **Choose file…** in the General pane.
- [ ] Confirm the native `#32770` Open dialog is owned/modal to the Settings window.
- [ ] Click **Cancel** → main window regains focus and displays `Selection cancelled.` / `Seleção cancelada.`.
- [ ] Click **Choose file…** again, pick a real `.txt` file and click **Open** → main window regains focus and displays the chosen path (`Selected file: …`).
- [ ] Verify keyboard/IME input in `Display name` still works immediately after the dialog closes.

## 5. Idle sanity check

- [ ] Leave the window untouched for 5 s after testing (pointer outside window) and confirm Task Manager shows **0% CPU** and **0% GPU** for `mako-settings-validator.exe`.

---

## Recording results

When complete, record pass/fail notes and any observed OS/DPI quirks in [host-gate.md](host-gate.md) to flip the Windows host gate verdict.
