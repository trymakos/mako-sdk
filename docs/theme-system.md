# Theme System — macOS Eras (`mako-theme`)

Mako's theme system supports **dramatic visual and structural layout changes** (e.g., *Golden Gate / Liquid Glass* ↔ *macOS 10 / Aqua*) without forcing every application to maintain separate per-theme UIs (`Apps × Themes`).

## How It Works

### 1. Apps Declare Semantic Structure
Instead of hand-drawing title bars, borders, or sidebars, every app returns a `WindowScaffold`:

```text
WindowScaffold {
    title,
    toolbar,
    sidebar,
    content,
    inspector,
    status_bar,
}
```

Controls are declared by semantic role (`Button::Primary`, `Button::Secondary`, `Button::Toolbar`, `Surface::Glass`, `Surface::Raised`, `ContextMenu`), never by hardcoded pixels or colors.

### 2. Each `ThemeSpec` Defines 5 Dimensions
1. **Tokens:** Light/Dark palettes, accent color, typography, corner radii, borders, shadows, and spacing density.
2. **`ChromeLayout`:** Structurally arranges `WindowScaffold` slots in `taffy`:
   - *Golden Gate (Liquid Glass):* floating island sidebar with outer margins, floating glass toolbar pills, large radii.
   - *Sonoma / Big Sur:* edge-docked full-height sidebar, unified toolbar.
   - *macOS 10 (Aqua / Classic):* separate title bar stacked above the toolbar, classic traffic lights, compact density.
3. **`WidgetPainter`:** Paints each semantic control using the era's material (`LiquidGlass`, `Frost`, `Aqua`, `BrushedMetal`, `Flat`), automatically degrading according to the active `QualityTier` (`High` / `Balanced` / `Lite`).
4. **Shell Surfaces:** `DockStyle`, `MenuBarStyle`, and `MenuStyle` so the Shell shifts eras in unison with apps. The contract types exist on `ThemeSpec` (`dock`, `menu_bar`, `menu`), but no shell compositor consumes them yet; see [shell-spike.md](shell-spike.md).
5. **Motion Profile:** Liquid spring curves vs. crisp classic transitions vs. `ReducedMotion`. `ThemeSpec.motion` (`MotionProfile`) is data only today and is not wired into `mako-ui` animation; `MotionPreference` remains the reduced-motion switch.

### 3. Optional Escape Hatch
When a specific app wants an era-specific detail (such as circular vs. rectangular Calculator buttons), it queries `ctx.theme().style_hints()` for that widget alone while inheriting everything else automatically.

### 4. Live Apply
Theme changes broadcast over lightweight IPC; open apps swap their active `ThemeSpec`, re-run `taffy` layout, and repaint immediately without restarting.
