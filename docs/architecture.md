# Architecture — mako-sdk

`mako-sdk` provides the declarative, themeable, cross-platform foundation (Windows 10, Windows 11, and Linux) shared by standalone apps (`mako-app-*`) and `mako-shell` windows (Settings, Finder, menus).

## Data Flow (MVU)

```text
Event (winit / mako-test)
   └─► Message
         └─► App::update(&mut state, msg)      [100% pure, no OS]
               └─► App::view(&state, &ctx)     [declarative widget tree]
                     └─► taffy layout + diff   [computes dirty rects]
                           └─► PaintList
                                 ├─► mako-render-cpu (default for light apps)
                                 └─► mako-render-gpu (on demand: live glass/video)
```

## Layers and Boundaries

1. **Pure Core (`#![forbid(unsafe_code)]`):**
   - `mako-core`: global preferences, `QualityTier`, `MotionPreference`, generic i18n engine.
   - `mako-theme`: `ThemeSpec`, design tokens, `ChromeLayout`, `WidgetPainter`, and Shell surface styles.
   - `mako-glass`: pure optical math (Snell refraction, blur, superellipse SDF) and spring physics.
   - `mako-ui`: `MakoApp` trait, declarative element tree, `taffy` wrapper, lazy text shaping with bounded LRU cache (2–4 MB), `accesskit`, and the canonical `ContextMenu`.
   - `mako-test`: executes `MakoApp` in memory, simulates clicks/keys/resizes, and asserts layout and menu state without opening real windows.
2. **Hybrid 2-Gear Rendering:**
   - `mako-render-cpu`: `tiny-skia` + `softbuffer` repainting dirty rects only → **~8–20 MB RAM**, zero GPU driver overhead, **0% CPU at idle**.
   - `mako-render-gpu`: DirectComposition/D3D11 (Win10/11) and `wgpu`/Wayland (Linux) enabled only when a surface needs live optical glass or video → **0% GPU at idle**.
3. **Platform Layer (`mako-platform`):**
   - Encapsulates `winit`, clipboard, native file dialogs, and per-OS windowing details.

## Quality Tiers (Low-End Hardware / 4 GB RAM)

| Tier | Target Hardware | Behavior |
| --- | --- | --- |
| `High` | Dedicated GPU / modern iGPU (Win11 / Linux) | Full Liquid Glass (real-time refraction + blur, 60–120 Hz) |
| `Balanced` | Legacy iGPU / Windows 10 | Half/quarter-resolution blur (4–8× lighter on GPU) |
| `Lite` | 4 GB RAM PCs / battery saver / accessibility | Frosted/translucent surfaces without continuous per-frame blur + shorter motion |

## Security & Inherited Constraints

- Zero DWM injection and zero injection into external processes.
- Translucent surfaces remain `WDA_NONE` on Windows.
- Consumer apps (`mako-app-*`) must **never** import OS APIs directly.
