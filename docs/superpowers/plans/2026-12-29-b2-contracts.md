# B2 — Contracts Promised by the Docs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: use `executing-plans` (inline) to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Close the enforceable contracts documented for Phase 0: injectable time in MVU, a real byte-bounded LRU glyph cache, catalog-owned UI text with a no-loose-text gate, and dependency/pinning gates that match the documented rules; release SDK `v0.2.0` and re-pin the calculator.

**Architecture:** The SDK session supplies a clock to `MakoApp::update` and `ViewContext` (production uses the system clock; tests inject a fixed one). `LazyFontCache` keeps a byte-budgeted LRU. The calculator owns every word in its i18n catalog, guarded by a source scan. `architecture_rules` checks all manifests and crate roots, and enforces the pinned SDK tag. No UI behaviour or visual output changes.

**Tech Stack:** Rust 2024, existing `mako-test`, `mako-render-cpu`, `calc-core`/`calc-app`, PowerShell/Git Bash.

**Spec:** `X:/Projects/mako-calculator/docs/spec.md`; `X:/Projects/mako-sdk/docs/architecture.md`; `X:/Projects/mako/docs/architecture-v2-design.md`; B2 scope from the architecture review.

## Global Constraints

- Max 500 lines per `.rs` file in both repositories (`architecture_rules`), `#![forbid(unsafe_code)]` in every calculator crate and SDK pure crates.
- No visual/UI behaviour change in B2: EN/PT catalog values added for moved labels must equal the current rendered text so B1 baselines stay pixel-identical.
- Calculator runtime deps stay `calc-core` + `mako-*`; only `mako-test` is dev-only; no direct OS/rendering/clipboard crates (`arboard` included in the forbidden list).
- Keep `X:/Projects/mako` untouched; work on `b2-contracts` branches in SDK and calculator.
- TDD: watch each new contract test fail before implementing; final checks: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` in both repos.
- SDK release: version `0.2.0` (breaking `MakoApp::update` signature), annotated tag `v0.2.0`; calculator pins `tag = "v0.2.0"`. Publication/merge needs the user's explicit go-ahead.
- Local `[patch]` requires the tag to exist on the remote; pre-publish verification may use the same local bare-mirror + git URL rewrite technique as B1.

## Review Focus

1. Clock: every `update` call and both `ViewContext` constructions receive the same injected value; tests never depend on wall time; a fixed-clock test proves "Today" stays today near UTC midnight; a day-later render shows "Yesterday".
2. Cache: the LRU evicts the least recently used glyph when the byte budget is exceeded, updates recency on hits, and `release_idle` resets the byte count; no entry can push the cache over budget after insertion.
3. Text: the gate catches labels like `2nd`, `mc`, `HEX`, `AND` while allowing IDs, shortcuts, single-character keys, math notation and documented format strings; both locale catalogs expose all new fields with the same rendered values.
4. Gates: dependency scanning covers all manifests, dependency tables, renamed packages, `workspace = true` and `arboard`; root SDK dependencies are git+tag pinned; every crate root is checked for unsafe forbidding; no `../mako-sdk` path in any manifest.
5. Release: calculator resolves SDK `v0.2.0` from GitHub without `[patch]`, tests pass, lock has no local path sources; docs reflect i18n/clock/cache contracts without touching B0's broader doc cleanup.

---

### Task 1: Injectable clock contract (SDK + calc-core + calculator)

**Files:**
- Modify: `X:/Projects/mako-sdk/crates/mako-core/src/types.rs`, `src/lib.rs`
- Modify: `X:/Projects/mako-sdk/crates/mako-ui/src/lib.rs`, `src/runtime.rs`
- Modify: `X:/Projects/mako-sdk/crates/mako-ui/tests/chrome_tests.rs`, `tests/motion_tests.rs`
- Create: `X:/Projects/mako-sdk/crates/mako-ui/tests/clock_tests.rs`
- Modify: `X:/Projects/mako-sdk/crates/mako-test/src/lib.rs`
- Modify: `X:/Projects/mako-calculator/crates/calc-core/src/{types.rs,engine.rs,programmer.rs,lib.rs}`, tests `engine_tests.rs`, `programmer_tests.rs`
- Modify: `X:/Projects/mako-calculator/crates/calc-app/src/{app.rs,history_ui.rs}`, tests `acceptance_matrix.rs`, `visual_snapshots.rs`

**Interfaces:**
- `mako_core::now_unix_seconds() -> i64` (std clock only in this helper).
- `ViewContext { theme, locale, window_size, now_unix_s: i64 }`.
- `MakoApp::update(&mut self, message: Self::Message, now_unix_s: i64) -> Vec<Command>`.
- `UiSession::now_unix_s(&self) -> i64`, `UiSession::set_now_unix_s(&mut self, now: i64)`; `TestHarness::set_now_unix_s(&mut self, now: i64)`; `TestHarness::new` uses fixed `DEFAULT_TEST_NOW_UNIX_S = 1_700_000_000`.
- `CalcEngine::evaluate(&mut self, now_unix_s: i64)`; `ProgrammerState::evaluate(&mut self, now_unix_s: i64) -> Option<HistoryEntry>`; internal evaluate helpers take the timestamp; remove `SystemTime`/`now_unix_seconds` from `calc-core`.
- `calc-app` uses `now_unix_s` from `update` for `Evaluate` and `ProgMsg::Evaluate`; `history_ui` uses `ctx.now_unix_s`.

**Steps (TDD order):**
- [ ] **Step 1 (scaffold):** Add the SDK clock API and signature changes above, updating tests to accept `_now_unix_s`. Keep calc-core/history rendering on wall time temporarily; update only `CalculatorApp::update` signature to ignore `_now_unix_s` so everything compiles.
- [ ] **Step 2 (RED):** Add `clock_injection_controls_history_timestamps_and_buckets` in `acceptance_matrix.rs`: `TestHarness::set_now_unix_s(86_430)`, type `1 + 2 Enter`, open history, assert the rendered text contains `Today`; then `set_now_unix_s(86_430 + 86_400)` and render, assert `Yesterday` and no `Today`. It must fail because the entry is still stamped with the system clock.
- [ ] **Step 3 (GREEN):** Move `now` through `CalcEngine::evaluate`, `ProgrammerState::evaluate` and their internal helpers; replace `history_ui` wall clock with `ctx.now_unix_s`; remove SystemTime from `calc-core`; make `update` pass `now_unix_s`. Re-run the test → PASS.
- [ ] **Step 4:** Update or add SDK tests: `mako-ui/tests/clock_tests.rs` proves `set_now_unix_s` reaches both `update` and `view` and changes on a second set. Update calc-core tests to pass explicit timestamps; assert one stored `HistoryEntry.timestamp_unix_s`.
- [ ] **Step 5:** Set visual snapshots to `FIXTURE_NOW = 1_700_000_000`; `realistic_history_at(FIXTURE_NOW)` and `open_history_harness` calls `set_now_unix_s(FIXTURE_NOW)`. Remove `now_unix_seconds` from visual tests. Baseline PNGs must stay byte-identical.
- [ ] **Step 6:** Run all tests, `fmt`, `clippy`; commit.

### Task 2: Byte-bounded LRU glyph cache (SDK)

**Files:**
- Modify: `X:/Projects/mako-sdk/crates/mako-render-cpu/src/text.rs`

**Interfaces:**
- `const MAX_GLYPH_BYTES: usize = 2 * 1024 * 1024;` (2 MiB bitmap budget; document that font bytes are separate and the warm Regular subset remains).
- `CachedGlyph { metrics, bitmap, last_used: u64 }`; `LazyFontCache { glyphs, glyph_bytes: usize, glyph_clock: u64 }`.
- Private `insert_glyph(&mut self, key, glyph)` and `glyph_cache_bytes(&self) -> usize` (testable inside `text.rs`).
- `rasterize` bumps recency on a hit and evicts the least-recently-used glyph(s) after insertion until bytes ≤ budget; `release_idle` sets `glyph_bytes = 0` with the glyph map.

**Steps:**
- [ ] **Step 1 (RED):** Add unit tests in `text.rs`:
  - `glyph_cache_stays_within_byte_budget_and_evicts_lru`: get a real `Metrics` via one rasterized glyph, clear, insert ~20 synthetic glyphs with 200,000-byte bitmaps; assert `glyph_cache_bytes() <= MAX_GLYPH_BYTES`, all present keys fit, the oldest were evicted, and refreshing an older key before a new insert keeps it while evicting the next oldest.
  - `release_idle_resets_glyph_cache_bytes`: after inserts, `release_idle()` → bytes 0 and no glyphs.
  - These fail before the fields/methods/eviction exist.
- [ ] **Step 2 (GREEN):** Implement recency, byte accounting and LRU eviction; keep the current public API unchanged (`has_cached_resources`, `release_idle`, `rasterize`).
- [ ] **Step 3:** Run `cargo test -p mako-render-cpu`; verify existing `release_idle_caches...` test still passes; run workspace tests, fmt, clippy; commit.

### Task 3: Text-ownership gate and complete i18n catalog (calculator)

**Files:**
- Create: `X:/Projects/mako-calculator/crates/calc-app/tests/no_loose_text.rs`
- Modify: `X:/Projects/mako-calculator/crates/calc-app/src/i18n.rs`
- Modify: `X:/Projects/mako-calculator/crates/calc-app/src/{sci_keypad.rs,prog_keypad.rs,programmer_ui.rs}`

**Steps:**
- [ ] **Step 1 (RED):** Add `no_loose_text.rs` scanning all `crates/calc-app/src/**/*.rs` except `i18n.rs` and `main.rs`. Parse string literals (comments/char literals ignored), ignore literals with no alphabetic character, single-character literals, IDs (`btn-`, `key-`, `menu-`, `prog-`, `sci-`, `history-`, `display-`, `calc-`, `keypad-`, `sidebar-` prefixes), shortcuts (`Ctrl/Shift/Alt/Win+`), math notation (all alphabetic runs in `x`, `y`, `e`, `ln`, `log`, `EE`) and documented format strings (`{} U+{:04X}`, `{} 0x{:02X}`); report every other literal with file:line. Add a self-test proving the guard catches `2nd`, `mc`, `HEX`, `AND`, `Hello` and allows IDs/shortcuts/notation. Run → RED listing the hardcoded labels.
- [ ] **Step 2:** Add catalog fields to `Strings` and both `EN_US`/`PT_BR` with the exact current values:
  - `key_mc`, `key_m_plus`, `key_m_minus`, `key_mr`, `key_second` (`mc`, `m+`, `m-`, `mr`, `2nd`)
  - `prog_base_hex`, `prog_base_dec`, `prog_base_oct`, `prog_base_bin` (`HEX`, `DEC`, `OCT`, `BIN`)
  - `prog_not`, `prog_word_bits` (`NOT`, `{}-bit`)
  - `prog_and`, `prog_or`, `prog_nor`, `prog_xor`, `prog_rol`, `prog_ror`, `prog_twos`, `prog_ones`, `prog_ff`, `prog_00`, `prog_mod` (`AND`, `OR`, `NOR`, `XOR`, `RoL`, `RoR`, `2's`, `1's`, `FF`, `00`, `Mod`)
- [ ] **Step 3:** Replace the literals in `sci_keypad.rs`, `prog_keypad.rs`, `programmer_ui.rs` with `s.*` (word width via `s.prog_word_bits.replace("{}", ...)`; leave math notation and the two technical char-badge formats as allowed notation). Run the gate → GREEN.
- [ ] **Step 4:** Run all calculator tests; visual baselines must stay byte-identical (EN/PT values equal old text). fmt/clippy; commit.

### Task 4: Architecture rule hardening (calculator + SDK)

**Files:**
- Modify: `X:/Projects/mako-calculator/crates/calc-core/tests/architecture_rules.rs`
- Modify: `X:/Projects/mako-sdk/crates/mako-core/tests/architecture_rules.rs` (missing pure crate roots must fail)
- Modify docs: `X:/Projects/mako-calculator/AGENTS.md`, `X:/Projects/mako-calculator/docs/architecture.md` (forbidden list includes `arboard`; clock/i18n gate notes)

**Steps:**
- [ ] **Step 1 (RED):** Extend the calculator rules with helper-driven tests:
  - dependency scan across every `Cargo.toml` dependency table (including `[workspace.dependencies]` and `[target...dependencies]`), covering `dep = ...`, `dep.workspace = true`, renamed `alias = { package = "..." }`, and inline tables; forbidden list includes `windows`, `windows-sys`, `windows_sys`, `winapi`, `wayland-client`, `x11rb`, `wgpu`, `tiny-skia`, `softbuffer`, `winit`, `arboard`; add helper self-tests for those forms.
  - all manifests contain no `../mako-sdk` path.
  - root `[workspace.dependencies]` `mako-*` entries use the github mako-sdk URL and a `tag = "..."` (no `branch`/`path`).
  - every crate has a `lib.rs`/`main.rs` with `#![forbid(unsafe_code)]` (existing behavior kept).
  - Run before implementing helper/manifest changes → RED (e.g., `no_relative...` only checked root; new self-tests fail). Note: if current manifests already satisfy the rule, the self-tests for the parser are the RED evidence (parser missing).
- [ ] **Step 2:** Implement the helpers and tests; update SDK `pure_crates_forbid_unsafe_code` to fail on a missing crate root; run workspace tests, fmt, clippy; commit.

### Task 5: Docs, version bump, pin and release

**Files:**
- Modify: `X:/Projects/mako-sdk/Cargo.toml` (version `0.2.0`), `README.md`, `docs/architecture.md`, `docs/roadmap.md`, `AGENTS.md` (i18n/clock/LRU wording; keep B0 items untouched)
- Modify: `X:/Projects/mako-calculator/Cargo.toml` (`tag = "v0.2.0"`), `Cargo.lock`, `docs/architecture.md`, `docs/acceptance.md`, `README.md`

**Steps:**
- [ ] **Step 1:** Update docs to the actual contracts: `update(&mut self, msg, now_unix_s)`, clock injection, app-local catalogs with no shared engine/string catalog, bounded LRU (2 MiB), 8 stale-B0 items left for B0. Keep docs claims accurate; add `arboard` to the forbidden list. Bump SDK version to `0.2.0`.
- [ ] **Step 2:** Create local annotated tag `v0.2.0` on the final SDK commit. Update calculator pin to `tag = "v0.2.0"`, regenerate `Cargo.lock` with git sources (local mirror technique until publication), and verify no path sources. `.cargo/config.toml.example` stays unchanged.
- [ ] **Step 3:** Full verification in both repos (fmt, clippy, tests, baseline test, architecture rules); re-run `scripts/measure.ps1` on the release build and update `docs/acceptance.md` for v0.2.0 (SDK/tag/commit, counts, numbers, pin section). Local pre-publish clone against the mirror must pass.
- [ ] **Step 4 (STOP):** Ask the user for explicit permission to fast-forward/push `main` and publish tag `v0.2.0`; do not push before approval.
- [ ] **Step 5:** After approval: push SDK `main` + tag `v0.2.0`; push calculator `main`; run a fresh GitHub clone outside the repo tree (`cargo test --workspace`, lock unchanged) and let CI run (`check` Win/Ubuntu + `measure-linux`); record results in `docs/acceptance.md` and commit/push the docs update. Report evidence, deferred minors and limitations.

## Open Questions

- Linux's idle trim and Windows 10 runtime remain outside B2 (documented limitations).
- B0 (recording renderer/host/GPU/accessibility decisions and cleaning stale README/roadmap/accesskit claims) remains the next block; B2 only adjusts claims touched by its contracts.
