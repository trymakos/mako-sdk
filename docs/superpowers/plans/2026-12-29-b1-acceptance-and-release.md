# B1 — Phase 0 Acceptance Evidence & Pinnable Release Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: use `executing-plans` (inline, this session) to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn Phase 0's acceptance claims into evidence: measured idle resources, regression-locked visual baselines, complete keyboard/theme acceptance tests, and an SDK tag `v0.1.0` that `mako-calculator` pins without `[patch]`.

**Architecture:** Keep all UI behavior unchanged. `mako-test` gains compressed PNG output and a roundtrip test; `mako-calculator` gains a public-API acceptance matrix and committed PNG baselines; small scripts measure idle WorkingSet/RSS and CPU; the SDK is tagged and the calculator pins `tag = "v0.1.0"`.

**Tech Stack:** Rust 2024, `flate2` (test harness only), PowerShell 7, Bash, existing `mako-test`/`TestHarness`.

**Spec:** `X:/Projects/mako-calculator/docs/spec.md` (acceptance criteria), `X:/Projects/mako/docs/architecture-v2-design.md` (constraints), `X:/Projects/mako-sdk/docs/architecture.md`.

## Global Constraints

- Max 500 lines per `.rs` file in `mako-sdk` and `mako-calculator` (enforced by `architecture_rules`).
- `#![forbid(unsafe_code)]` everywhere in `mako-sdk` pure crates, `mako-test`, and the whole calculator repository.
- Calculator dependencies stay `calc-core` + `mako-core`, `mako-theme`, `mako-ui`, `mako-platform`; `mako-test` stays dev-only. Only `.cargo/config.toml` may hold local `[patch]` paths.
- No visual or behavioral UI changes in B1. Baselines record the current renderer output.
- Do not touch `X:/Projects/mako` (main Mako) in this block.
- Targets remain: idle WorkingSet < 20 MB, 0% idle CPU, Windows 10/11 + Linux support. Never claim Linux runtime evidence without running on Linux.
- Tag the SDK `v0.1.0`; pin every SDK dependency in the calculator with `tag = "v0.1.0"`. Never commit a `Cargo.lock` whose `mako-*` entries point at local paths.
- Merging/pushing to shared branches and pushing tags/publication require the user's explicit go-ahead before the action.
- Do not leave a running `mako-calculator.exe` after measurement; close gracefully, fall back to kill only as a reported failure.

## Review Focus

1. Snapshot PNGs are valid, smaller than raw pixels, deterministic across repeated runs, and the baseline test fails when a single pixel changes.
2. Keyboard tests exercise `MakoApp::on_key` through `TestHarness::press_key`, not direct `CalcMessage` dispatch; they cover Enter, Escape, Backspace, digits, operators and the existing Ctrl+C/V path.
3. Theme matrix covers 2 themes × 2 color modes × 3 calculator modes plus reverse switch, and does not hide clipping behind the default theme.
4. The measurement script measures after the 2 s idle policy, closes the app without leftovers, reports actual numbers (not targets), and Linux evidence is only recorded when actually run on Linux.
5. The published tag resolves without `[patch]`; the local `[patch]` workflow still works; the committed lock keeps git sources and the tag SHA.

---

### Task 1: Compress snapshot PNGs in `mako-test`

**Files:**
- Modify: `X:/Projects/mako-sdk/Cargo.toml` (add `flate2` workspace dependency)
- Modify: `X:/Projects/mako-sdk/crates/mako-test/Cargo.toml` (use `flate2`)
- Modify: `X:/Projects/mako-sdk/crates/mako-test/src/snapshot.rs`

**Interfaces:**
- Consumes: existing `write_window_snapshot_png(list, shadow_margin_dip, scale, backdrop, path) -> Result<(u32, u32), String>`.
- Produces: same signature; output PNG is zlib-compressed with `flate2`. A `#[cfg(test)]` test module proves the PNG roundtrips.

- [ ] **Step 1: Add the test-only dependency.** Add `flate2 = "1.1"` (default features = rust backend) to workspace dependencies and `flate2.workspace = true` to `mako-test`.
- [ ] **Step 2: Write the failing test** in `snapshot.rs`:
  - Build a 256×64 RGBA buffer with a deterministic repeating pattern (e.g. vertical stripes plus varying channels).
  - Call `write_rgba_png(path, 256, 64, &rgba)`.
  - Parse PNG signature/chunks: assert `IHDR` is 256×64 RGBA, collect `IDAT`, zlib-decompress it with `flate2::read::ZlibDecoder`, assert the result equals the raw scanlines (filter byte 0 + row bytes).
  - Assert the PNG file size is less than the raw RGBA size (256*64*4), which fails with the current stored-DEFLATE writer.
- [ ] **Step 3: Run RED:** `cargo test -p mako-test png_output_is_compressed_and_roundtrips`. Expected: FAIL on the compressed-size assertion.
- [ ] **Step 4: Implement compression.** Replace `wrap_zlib_stored`/`adler32` with a `ZlibEncoder<Vec<u8>>` using `Compression::default()`; keep CRC32 and PNG chunk writing. `write_rgba_png` keeps its signature.
- [ ] **Step 5: Run GREEN:** `cargo test -p mako-test` (all pass); verify a generated PNG opens in Pillow (valid image, expected dimensions).
- [ ] **Step 6: Commit** on branch `b1-acceptance-release`: `test(mako-test): compress snapshot PNG output and prove PNG roundtrip`.

### Task 2: Calculator acceptance matrix tests

**Files:**
- Create: `X:/Projects/mako-calculator/crates/calc-app/tests/acceptance_matrix.rs`

**Interfaces:**
- Consumes: `CalculatorApp`, `TestHarness` (click/press_key/set_theme/set_color_mode/has_node/rect/assert_no_clipped_buttons/render), `Key`, `Modifiers`, `ThemeId`, `ColorMode`, `CalcMode`.
- Produces: five integration tests, public-API only, no production code expected to change unless a real defect is exposed.

- [ ] **Step 1: Write the tests first.**
  - `physical_keyboard_covers_digits_operators_enter_backspace_and_escape`: type `12`, Backspace → `1`; `+3` Enter → `4`; `*6` Enter → `24`; `/8` Enter → `3`; then Escape → clears; also `1.5 + 2` Enter → `3.5`, `2 ^ 3` Enter → `8`, and parentheses `2 * (3 + 4)` Enter → `14`. Assert through `h.app().display_value()`.
  - `programmer_keyboard_hex_backspace_and_clear_work`: Ctrl+3, click `prog-base-hex`, type `ff` → display `FF`, Backspace → `F`, Escape → clear (`0`); assert no clipped controls.
  - `all_theme_color_and_mode_combinations_relayout_without_clipping`: for each theme (Golden Gate, macOS 10), color mode (Dark, Light), and mode (Basic, Scientific, Programmer): new harness, apply theme/color, switch mode with Ctrl+1/2/3, assert `theme().id`, `theme().mode`, `app().mode()`, expected nodes (`key-0` / `sci-sin` / `prog-base-hex`), `assert_no_clipped_buttons()`, and non-empty render.
  - `history_drawer_keeps_layout_clean_in_both_themes_and_color_modes`: for both themes × both colors, enter a calculation, open History, assert `history_open`, `history-item-0`, sidebar and keypad rects do not intersect, no clipped controls, non-empty render.
  - `theme_switch_roundtrip_via_canonical_menu_restores_geometry`: via right-click context menu switch Golden Gate → macOS 10 → Golden Gate; assert theme id, `chrome.separate_titlebar`, that geometry changes on switch and returns to the original on the reverse switch, no clipped controls.
- [ ] **Step 2: Run the new file:** `cargo test -p calc-app --test acceptance_matrix`. Expected: PASS (acceptance tests of existing behavior) or FAIL revealing a real layout/keyboard defect. If a defect appears, keep the failing test, fix the minimal production cause, rerun until green, and record a ruling.
- [ ] **Step 3: Commit:** `test(calculator): cover keyboard flows and full theme/mode matrix`.

### Task 3: Visual snapshot baselines with assertions

**Files:**
- Modify: `X:/Projects/mako-calculator/crates/calc-app/tests/visual_snapshots.rs`
- Modify: `X:/Projects/mako-calculator/.gitignore` (un-ignore checked-in baselines)
- Create: `X:/Projects/mako-calculator/crates/calc-app/tests/snapshots/01_...png` … `10_...png`

**Interfaces:**
- Consumes: `TestHarness::write_snapshot_png`, `CalculatorApp`, `HistoryEntry`, `now_unix_seconds`, `Color`, `ColorMode`, `Locale`, `MotionPreference`, `ThemeId`, `TrafficButton`.
- Produces: shared `render_all(dir) -> Vec<&'static str>`; two tests: existing ignored human audit and new `snapshot_baselines_match`.

- [ ] **Step 1: Refactor scenario creation** into `fn render_all(dir: &Path) -> Vec<&'static str>` that performs the existing 10 scenarios and returns their file names. Keep `render_visual_audit_snapshots` writing to `MAKO_CALC_SNAPSHOT_DIR` / temp.
- [ ] **Step 2: Add `snapshot_baselines_match`:**
  - Baseline directory: `Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots")`.
  - Render into a temp directory; compare each generated file byte-for-byte with its baseline; on mismatch, report the changed names and leave the generated PNGs in temp for inspection.
  - If `MAKO_CALC_SNAPSHOT_UPDATE=1`, copy the generated files into the baseline dir and return.
  - Missing baseline fails with the update command: `MAKO_CALC_SNAPSHOT_UPDATE=1 cargo test -p calc-app --test visual_snapshots snapshot_baselines_match -- --nocapture`.
  - Gate on Windows only for now with `#[cfg_attr(not(windows), ignore = "Windows baselines only; generate Linux baselines on Linux before enabling")]`.
- [ ] **Step 3: Add the `.gitignore` exception** for `crates/calc-app/tests/snapshots/*.png` (the repo ignores all `*.png`).
- [ ] **Step 4: Generate baselines** with `MAKO_CALC_SNAPSHOT_UPDATE=1 cargo test -p calc-app --test visual_snapshots snapshot_baselines_match -- --nocapture`; confirm total PNG size ~< 2 MB and all images are valid RGBA.
- [ ] **Step 5: Verify RED-on-change:** flip one pixel/byte in one committed baseline, run `snapshot_baselines_match` and observe failure naming the file; restore the baseline with `git checkout --`. Run the test again → PASS.
- [ ] **Step 6: Run the audit test** (`--ignored`) to confirm PNGs are still produced for manual review; then commit baselines + test: `test(calculator): assert visual snapshots against committed baselines`.

### Task 4: Idle measurement tooling and recorded acceptance

**Files:**
- Create: `X:/Projects/mako-calculator/scripts/measure.ps1`
- Create: `X:/Projects/mako-calculator/scripts/measure.sh`
- Create/modify: `X:/Projects/mako-calculator/docs/acceptance.md`, `docs/spec.md`, `README.md`

**Interfaces:**
- `measure.ps1` params: `Exe` (default `target/release/mako-calculator.exe`), `SettleMs` (3500), `SampleSeconds` (10), `Runs` (2), `Build` switch.
- `measure.sh` args/env: `EXE`, `SETTLE_MS`, `SAMPLE_SECONDS`, `RUNS` (defaults 3.5s / 10s / 2). Requires a display; document `xvfb-run -a bash scripts/measure.sh`.
- Both print: binary bytes + SHA256, per-run idle WorkingSet/RSS after settle, private/peak where available, CPU seconds over the sample, CPU % of one core and of all cores, final memory, clean-close status, and a short summary. Exit non-zero if the app cannot start or does not exit cleanly.

**Measurement details:**
- Windows: `Start-Process -PassThru`; sleep `SettleMs`; read `WorkingSet64`, `PrivateMemorySize64`, `PeakWorkingSet64`; read total CPU time, sleep `SampleSeconds`, read again; compute percent using `[Environment]::ProcessorCount`; close with `CloseMainWindow()` then wait 5 s; force only if necessary and report it. Use invariant decimal formatting. Ensure `finally` stops the process on failure.
- Linux: background the binary; read `/proc/<pid>/status` (`VmRSS`, `VmHWM`) and `/proc/<pid>/stat` utime+stime at settle and after sample; compute using `getconf CLK_TCK`; terminate gracefully, wait, report leftover. Do not require root. No measurement if no `$DISPLAY`/`$WAYLAND_DISPLAY` (exit with a clear message).
- CPU percentages: state both `% of one core` (delta / elapsed * 100) and `% of total` (delta / (elapsed * nproc) * 100), so 0% claims are unambiguous.

- [ ] **Step 1: Write both scripts**; run `bash -n scripts/measure.sh`; on Windows run `.\scripts\measure.ps1 -Runs 2` against a release build. Expected: exit 0, no leftover process, plausible numbers printed. (If the app cannot be closed via `CloseMainWindow`, fix the script using process/window APIs rather than leaving it running.)
- [ ] **Step 2: Build the release at the tagged SDK source** (Task 5 order: tag first, then measure) and run the script on Windows. Record exact outputs in `docs/acceptance.md` with: date/time, Windows version, CPU count, release profile, SDK tag/commit, binary size/SHA256, per-run WorkingSet/RSS after settle, peak, private memory, CPU sample seconds and percentages, clean-close result. Compare against `<20 MB` and `0% idle`; report PASS/FAIL honestly.
- [ ] **Step 3: Linux runtime:** if a Linux machine/container is actually available, run `scripts/measure.sh` (or with `xvfb-run -a`) and record results. If not available, state "not executed here" in `docs/acceptance.md` and leave the Linux part of the spec checkbox open. Do not infer Linux numbers from CI compilation.
- [ ] **Step 4: Update `docs/spec.md`** checkboxes: tick only items proven by the new tests/measurements; keep unverified items unchecked with a short note. Link `docs/acceptance.md` from `README.md`.
- [ ] **Step 5: Commit:** `test(calculator): measure idle resources and record Phase 0 acceptance`.

### Task 5: Pin, tag, and clean-clone verification

**Files:**
- Modify: `X:/Projects/mako-calculator/Cargo.toml` (all five SDK deps: `tag = "v0.1.0"`)
- Modify: `X:/Projects/mako-calculator/.cargo/config.toml.example` (add `mako-glass`)
- Modify: `X:/Projects/mako-calculator/Cargo.lock`
- Possibly update: docs after publishing.

**Interfaces:**
- SDK tag `v0.1.0` must point at the commit containing Task 1's `mako-test` changes.
- Calculator root manifest uses `{ git = "https://github.com/trymakos/mako-sdk.git", tag = "v0.1.0" }` for `mako-core`, `mako-theme`, `mako-ui`, `mako-platform`, `mako-test`. Local `.cargo/config.toml` stays unchanged with all seven patches.

- [ ] **Step 1: Finish SDK changes on `b1-acceptance-release`.** Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Record results. Commit remaining SDK files (plan included).
- [ ] **Step 2: Tag the SDK locally:** `git tag -a v0.1.0 -m "Mako SDK v0.1.0 — Phase 0 pilot baseline"` on the final SDK commit. (Do not push yet.)
- [ ] **Step 3: Update calculator manifest and example config;** keep `.cargo/config.toml` local. Update `Cargo.lock` to the git source at tag `v0.1.0`:
  - Either after publishing (if user approves push) run `cargo metadata`/`cargo check` with `.cargo/config.toml` temporarily moved aside so Cargo fetches the GitHub tag; or, pre-publication, point a temporary git URL rewrite at a local bare mirror containing the tag. The resulting lock must contain `source = "git+https://github.com/trymakos/mako-sdk.git?tag=v0.1.0#<sha>"` for all seven mako crates, no `path+file` sources.
  - Restore `.cargo/config.toml` afterward. If a local patched build removes the `source` lines from `Cargo.lock` (observed in discovery), restore the git-source lock before committing (`git checkout -- Cargo.lock` or `git stash` the lock churn). Do not commit a lock with local paths.
- [ ] **Step 4: Run the full verification** in both repos (with local patch for calculator, then restore lock): fmt, clippy, tests, architecture rules, snapshot baseline test. Confirm measured release build from Task 4 matches the tagged source.
- [ ] **Step 5: STOP for publication permission.** Ask the user to approve: fast-forward `main` + push both repos, push tag `v0.1.0`, and keep `b1-acceptance-release` or PR as preferred. Do not merge/push without explicit approval.
- [ ] **Step 6: After approval, publish and verify:** push SDK `main` + tag `v0.1.0`, fast-forward/push calculator `main`; create a fresh temp clone of the calculator (no `.cargo/config.toml` present because it is gitignored); run `cargo test --workspace` (and `cargo build --release` if needed) against the GitHub tag. Confirm Cargo fetched `tag=v0.1.0`, exit 0, and that `Cargo.lock` in the clone is unchanged. Record the clone path/result and commit any final doc edits.
- [ ] **Step 7: Report** the B1 evidence: measured numbers, snapshot baseline size/test result, acceptance test results, tag/pin/clone verification, Linux status, and any deferred items. If publication is not approved, report exactly what is done locally and what remains pending.

## Validation Checklist

- [ ] `mako-sdk`: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass.
- [ ] `mako-calculator`: same three commands pass; `acceptance_matrix` and `snapshot_baselines_match` pass; architecture rules pass.
- [ ] A single changed baseline pixel makes `snapshot_baselines_match` fail and names the file.
- [ ] Baseline PNGs are valid images and total < 2 MB.
- [ ] `measure.ps1` runs 2+ measurements, prints real numbers, and leaves no process; values are recorded in `docs/acceptance.md`.
- [ ] `spec.md` checkboxes match evidence; Linux unverified items remain open if no Linux run happened.
- [ ] `Cargo.toml` uses `tag = "v0.1.0"`; `Cargo.lock` has git sources; clean clone without `[patch]` passes after publication.
- [ ] No changes in `X:/Projects/mako`.

## Open Questions

- Permission to fast-forward/push `main` and publish `v0.1.0` after local verification (required to finish the clean-clone check against GitHub).
- Is a Linux host/CI run available for the Linux RSS/CPU measurement? Otherwise that acceptance item stays open.
