# mako-render-cpu

- **Safety:** `#![forbid(unsafe_code)]`
- **Responsibility:** Dirty-rect CPU rendering backend (`tiny-skia` + `softbuffer`) for lightweight apps (~8–20 MB RAM, zero GPU context, 0% CPU at idle).
