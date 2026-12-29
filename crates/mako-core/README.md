# mako-core

- **Safety:** `#![forbid(unsafe_code)]`
- **Responsibility:** Shared base types (`QualityTier`, `MotionPreference`, `ThemeId`, `Locale`), the `now_unix_seconds()` clock helper, and no shared string catalog.
- **Constraint:** Zero OS/GPU dependencies and zero app-specific strings; each app owns its own i18n catalog.
