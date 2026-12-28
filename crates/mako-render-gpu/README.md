# mako-render-gpu

- **Safety:** Isolated FFI with mandatory `// SAFETY:` comments.
- **Responsibility:** On-demand GPU/compositor backend (D3D11/DirectComposition on Win10/11; `wgpu`/Wayland on Linux) for real-time optical glass and video, maintaining 0% GPU at idle.
