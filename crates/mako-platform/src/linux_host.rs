use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mako_core::{Point, Size};
use mako_render_cpu::CpuRenderer;
use mako_ui::{Command, MakoApp, UiSession};
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

use crate::RunConfig;

pub(crate) fn run_linux_app<A: MakoApp + 'static>(app: A, config: RunConfig) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| format!("failed to create event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);

    let session = UiSession::new(
        app,
        config.theme,
        config.mode,
        config.quality,
        config.locale,
    );
    let mut host = LinuxHost {
        session,
        renderer: CpuRenderer::new(),
        window: None,
        surface: None,
        cursor_pos: Point::ZERO,
        modifiers: ModifiersState::empty(),
        clipboard: arboard::Clipboard::new().ok(),
        needs_redraw: true,
        surface_needs_present: true,
        last_anim_step: None,
    };

    event_loop
        .run_app(&mut host)
        .map_err(|e| format!("event loop error: {e}"))
}

struct LinuxHost<A: MakoApp> {
    session: UiSession<A>,
    renderer: CpuRenderer,
    window: Option<Arc<Window>>,
    surface: Option<Surface<Arc<Window>, Arc<Window>>>,
    cursor_pos: Point,
    modifiers: ModifiersState,
    clipboard: Option<arboard::Clipboard>,
    needs_redraw: bool,
    surface_needs_present: bool,
    last_anim_step: Option<Instant>,
}

impl<A: MakoApp> LinuxHost<A> {
    fn execute_commands(&mut self, event_loop: &ActiveEventLoop) {
        for cmd in self.session.take_commands() {
            match cmd {
                Command::SetClipboard(text) => {
                    if let Some(cb) = self.clipboard.as_mut() {
                        let _ = cb.set_text(text);
                    }
                }
                Command::RequestPaste => {
                    if let Some(text) = self.clipboard.as_mut().and_then(|cb| cb.get_text().ok())
                        && self.session.handle_clipboard_text(text)
                    {
                        self.needs_redraw = true;
                    }
                }
                Command::Minimize => {
                    if let Some(win) = &self.window {
                        win.set_minimized(true);
                    }
                    self.renderer.release_idle_caches();
                    self.session.invalidate_full_frame();
                    self.surface_needs_present = true;
                }
                Command::Quit => event_loop.exit(),
                Command::FileDialog(_) => {}
                Command::SetTheme(_) | Command::SetColorMode(_) | Command::SetQuality(_) => {}
            }
        }
    }

    fn present_frame(&mut self) {
        self.needs_redraw = false;
        let frame = self.session.render_frame();
        let Some(window) = self.window.as_ref() else {
            return;
        };
        if let Some(new_size) = frame.resize_window_to {
            let _ = window.request_inner_size(LogicalSize::new(new_size.width, new_size.height));
        }
        if frame.dirty_rects.is_empty() && !self.surface_needs_present {
            return;
        }
        self.surface_needs_present = false;
        let scale = window.scale_factor() as f32;
        let dirty = if frame.dirty_rects.is_empty() {
            vec![mako_core::Rect::new(
                0.0,
                0.0,
                frame.paint_list.size.width,
                frame.paint_list.size.height,
            )]
        } else {
            frame.dirty_rects
        };
        let (w_px, h_px, pixels) = {
            self.renderer.set_quality(self.session.theme().quality);
            self.renderer.render_xrgb(&frame.paint_list, &dirty, scale)
        };

        if let Some(surface) = self.surface.as_mut()
            && let (Some(nw), Some(nh)) = (NonZeroU32::new(w_px), NonZeroU32::new(h_px))
            && surface.resize(nw, nh).is_ok()
            && let Ok(mut buffer) = surface.buffer_mut()
        {
            let len = buffer.len().min(pixels.len());
            buffer[..len].copy_from_slice(&pixels[..len]);
            let _ = buffer.present();
        }
    }
}

impl<A: MakoApp> ApplicationHandler for LinuxHost<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let initial = self.session.window_size();
        let attrs = Window::default_attributes()
            .with_title(self.session.title())
            .with_decorations(false)
            .with_inner_size(LogicalSize::new(initial.width, initial.height));
        let Ok(win) = event_loop.create_window(attrs) else {
            event_loop.exit();
            return;
        };
        let win = Arc::new(win);
        self.surface = Context::new(win.clone())
            .ok()
            .and_then(|ctx| Surface::new(&ctx, win.clone()).ok());
        self.window = Some(win);
        self.needs_redraw = true;
        self.surface_needs_present = true;
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(phys) => {
                if let Some(win) = &self.window {
                    let scale = win.scale_factor() as f32;
                    self.session.set_window_size(Size::new(
                        phys.width as f32 / scale,
                        phys.height as f32 / scale,
                    ));
                    self.surface_needs_present = true;
                    self.needs_redraw = true;
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.session.invalidate_full_frame();
                self.surface_needs_present = true;
                self.needs_redraw = true;
            }
            WindowEvent::Focused(focused) => {
                if self.session.set_active(focused) {
                    self.needs_redraw = true;
                }
                if focused {
                    self.surface_needs_present = true;
                    self.needs_redraw = true;
                }
            }
            WindowEvent::CursorLeft { .. } => {
                if self.session.handle_pointer_leave() {
                    self.needs_redraw = true;
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(win) = &self.window {
                    let scale = win.scale_factor() as f32;
                    self.cursor_pos =
                        Point::new(position.x as f32 / scale, position.y as f32 / scale);
                    if self.session.handle_pointer_move(self.cursor_pos) {
                        self.needs_redraw = true;
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let changed = match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        if self.session.hit_zone(self.cursor_pos) == mako_ui::HitZone::Caption {
                            if let Some(win) = &self.window {
                                let _ = win.drag_window();
                            }
                            false
                        } else {
                            self.session.handle_left_down(self.cursor_pos)
                        }
                    }
                    (MouseButton::Left, ElementState::Released) => {
                        self.session.handle_left_up(self.cursor_pos)
                    }
                    (MouseButton::Right, ElementState::Pressed) => {
                        self.session.handle_right_click(self.cursor_pos)
                    }
                    _ => false,
                };
                if changed {
                    self.needs_redraw = true;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y * 1.5,
                    winit::event::MouseScrollDelta::PixelDelta(pos) => pos.y as f32 / 24.0,
                };
                if self.session.handle_scroll(self.cursor_pos, lines) {
                    self.needs_redraw = true;
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let Some(ev) = map_winit_key(&event.logical_key, self.modifiers)
                    && self.session.handle_key(ev)
                {
                    self.needs_redraw = true;
                }
            }
            WindowEvent::RedrawRequested => {
                self.surface_needs_present = true;
                self.present_frame();
                return;
            }
            _ => {}
        }
        self.execute_commands(event_loop);
        if self.needs_redraw
            && let Some(w) = &self.window
        {
            w.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.session.is_animating() {
            let now = Instant::now();
            let dt = self.last_anim_step.replace(now).map_or(1.0 / 60.0, |p| {
                now.saturating_duration_since(p)
                    .as_secs_f32()
                    .clamp(0.001, 0.05)
            });
            let still = self.session.step_animations(dt);
            self.needs_redraw = true;
            if let Some(w) = &self.window {
                w.request_redraw();
            }
            if still {
                event_loop.set_control_flow(ControlFlow::WaitUntil(now + Duration::from_millis(8)));
            } else {
                self.last_anim_step = None;
                event_loop.set_control_flow(ControlFlow::Wait);
            }
        } else {
            self.last_anim_step = None;
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

fn map_winit_key(key: &WinitKey, state: ModifiersState) -> Option<mako_ui::KeyEvent> {
    let mapped = match key {
        WinitKey::Named(NamedKey::Enter) => mako_ui::Key::Enter,
        WinitKey::Named(NamedKey::Escape) => mako_ui::Key::Escape,
        WinitKey::Named(NamedKey::Backspace) => mako_ui::Key::Backspace,
        WinitKey::Named(NamedKey::Delete) => mako_ui::Key::Delete,
        WinitKey::Named(NamedKey::Tab) => mako_ui::Key::Tab,
        WinitKey::Named(NamedKey::ArrowUp) => mako_ui::Key::ArrowUp,
        WinitKey::Named(NamedKey::ArrowDown) => mako_ui::Key::ArrowDown,
        WinitKey::Character(s) => mako_ui::Key::Character(s.to_string()),
        _ => return None,
    };
    Some(mako_ui::KeyEvent {
        key: mapped,
        modifiers: mako_ui::Modifiers {
            ctrl: state.control_key(),
            shift: state.shift_key(),
            alt: state.alt_key(),
            meta: state.super_key(),
        },
    })
}
