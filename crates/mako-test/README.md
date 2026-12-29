# mako-test

- **Safety:** `#![forbid(unsafe_code)]`
- **Responsibility:** Headless test harness for MVU apps, `taffy` layout, dynamic window resizing, keyboard shortcuts, and `ContextMenu` without opening real windows or stealing focus. `TestHarness::new` uses the fixed `TEST_NOW_UNIX_S`; `set_now_unix_s` injects another clock.
