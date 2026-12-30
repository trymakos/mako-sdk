use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mako_core::{Point, Size};
use mako_render_cpu::CpuRenderer;
use mako_ui::{Command, MakoApp, UiSession};
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, Ime, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};
use winit::window::{CursorIcon, ResizeDirection, Window, WindowId};

use crate::RunConfig;
use crate::idle_policy::IdleMemoryPolicy;
use crate::linux_a11y::{LinuxA11y, LinuxUserEvent};
use crate::linux_support::{
    LinuxResizeEdge, detect_linux_reduced_motion, ime_cursor_area_logical, linux_resize_edge,
    show_linux_file_dialog,
};

const RESIZE_EDGE_DIP: f32 = 6.0;

pub(crate) fn run_linux_app<A: MakoApp + 'static>(app: A, config: RunConfig) -> Result<(), String> {
    let event_loop = EventLoop::<LinuxUserEvent>::with_user_event()
        .build()
        .map_err(|e| format!("failed to create event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();

    let mut session = UiSession::new(
        app,
        config.theme,
        config.mode,
        config.quality,
        config.locale,
    );
    session.set_motion_preference(detect_linux_reduced_motion());
    let mut host = LinuxHost {
        session,
        renderer: CpuRenderer::new(),
        proxy,
        window: None,
        a11y: None,
        surface: None,
        cursor_pos: Point::ZERO,
        modifiers: ModifiersState::empty(),
        clipboard: arboard::Clipboard::new().ok(),
        idle: IdleMemoryPolicy::new(Instant::now()),
        ime_allowed: false,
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
    proxy: EventLoopProxy<LinuxUserEvent>,
    window: Option<Arc<Window>>,
    a11y: Option<LinuxA11y>,
    surface: Option<Surface<Arc<Window>, Arc<Window>>>,
    cursor_pos: Point,
    modifiers: ModifiersState,
    clipboard: Option<arboard::Clipboard>,
    idle: IdleMemoryPolicy,
    ime_allowed: bool,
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
                    self.idle.set_minimized(true);
                    self.release_idle_caches();
                }
                Command::FileDialog(req) => {
                    let result = show_linux_file_dialog(&req);
                    if self.session.handle_file_result(&req.id, result) {
                        self.needs_redraw = true;
                    }
                }
                Command::Quit => event_loop.exit(),
                Command::SetTheme(_) | Command::SetColorMode(_) | Command::SetQuality(_) => {}
            }
        }
    }

    fn release_idle_caches(&mut self) {
        self.renderer.release_idle_caches();
        self.session.invalidate_full_frame();
        self.surface_needs_present = true;
        self.idle.mark_dib_released();
    }

    fn sync_ime(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let caret = self.session.ime_caret_point();
        let want = caret.is_some();
        if want != self.ime_allowed {
            window.set_ime_allowed(want);
            self.ime_allowed = want;
        }
        if let Some(caret) = caret {
            let (x, y, w, h) = ime_cursor_area_logical(caret);
            window.set_ime_cursor_area(LogicalPosition::new(x, y), LogicalSize::new(w, h));
        }
    }

    fn sync_resize_cursor(&self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        if !self.session.resizable() || self.session.open_menu().is_some() {
            window.set_cursor(CursorIcon::Default);
            return;
        }
        let icon = linux_resize_edge(self.cursor_pos, self.session.window_size(), RESIZE_EDGE_DIP)
            .map(to_resize_direction)
            .map(CursorIcon::from)
            .unwrap_or(CursorIcon::Default);
        window.set_cursor(icon);
    }

    fn present_frame(&mut self) {
        self.needs_redraw = false;
        let frame = self.session.render_frame();
        let Some(window) = self.window.as_ref() else {
            return;
        };
        if let Some(new_size) = frame.resize_window_to
            && !self.session.is_user_resized()
        {
            let _ = window.request_inner_size(LogicalSize::new(new_size.width, new_size.height));
        }
        let scale = window.scale_factor() as f32;
        if let Some(a11y) = self.a11y.as_mut() {
            a11y.sync(&self.session, scale);
        }
        self.sync_ime();

        if frame.dirty_rects.is_empty() && !self.surface_needs_present {
            return;
        }
        self.surface_needs_present = false;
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
            self.idle.mark_frame_presented(Instant::now());
        }
    }
}

impl<A: MakoApp> ApplicationHandler<LinuxUserEvent> for LinuxHost<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let initial = self.session.window_size();
        let mut attrs = Window::default_attributes()
            .with_title(self.session.title())
            .with_decorations(false)
            .with_visible(false)
            .with_resizable(self.session.resizable())
            .with_inner_size(LogicalSize::new(initial.width, initial.height));
        if self.session.resizable() {
            let min = self.session.min_size();
            attrs = attrs.with_min_inner_size(LogicalSize::new(min.width, min.height));
        }
        let Ok(win) = event_loop.create_window(attrs) else {
            event_loop.exit();
            return;
        };
        let win = Arc::new(win);
        let a11y = LinuxA11y::new(event_loop, &win, self.proxy.clone());
        win.set_visible(true);
        self.surface = Context::new(win.clone())
            .ok()
            .and_then(|ctx| Surface::new(&ctx, win.clone()).ok());
        self.a11y = Some(a11y);
        self.window = Some(win);
        self.needs_redraw = true;
        self.surface_needs_present = true;
        self.sync_ime();
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: LinuxUserEvent) {
        let LinuxUserEvent::AccessKit(ak_event) = event;
        let changed = match (self.a11y.as_mut(), self.window.as_ref()) {
            (Some(a11y), Some(win)) => a11y.handle_user_event(ak_event, &mut self.session, win),
            _ => false,
        };
        if changed {
            self.needs_redraw = true;
        }
        self.execute_commands(event_loop);
        self.sync_ime();
        if self.needs_redraw
            && let Some(w) = &self.window
        {
            w.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let (Some(win), Some(a11y)) = (self.window.as_ref(), self.a11y.as_mut()) {
            a11y.process_event(win, &event);
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(phys) => {
                if let Some(win) = &self.window {
                    let scale = win.scale_factor() as f32;
                    let body = Size::new(phys.width as f32 / scale, phys.height as f32 / scale);
                    if self.session.resizable() {
                        self.session.set_window_size(body);
                    }
                    self.idle.set_minimized(phys.width == 0 || phys.height == 0);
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
                if !focused && self.session.finish_ime_composition() {
                    self.needs_redraw = true;
                }
                if self.session.set_active(focused) {
                    self.needs_redraw = true;
                }
                if focused {
                    self.idle.set_minimized(false);
                    self.surface_needs_present = true;
                    self.needs_redraw = true;
                }
            }
            WindowEvent::Ime(ime) => match ime {
                Ime::Enabled => self.sync_ime(),
                Ime::Preedit(text, _) => {
                    let changed = if text.is_empty() {
                        self.session.cancel_ime_preedit()
                    } else {
                        self.session.set_ime_preedit(text)
                    };
                    if changed {
                        self.needs_redraw = true;
                    }
                }
                Ime::Commit(text) => {
                    if self.session.commit_ime_text(&text) {
                        self.needs_redraw = true;
                    }
                }
                Ime::Disabled => {
                    if self.session.cancel_ime_preedit() {
                        self.needs_redraw = true;
                    }
                }
            },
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
                    self.sync_resize_cursor();
                    if self.session.handle_pointer_move(self.cursor_pos) {
                        self.needs_redraw = true;
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let changed = match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        if self.session.resizable()
                            && self.session.open_menu().is_none()
                            && let Some(edge) = linux_resize_edge(
                                self.cursor_pos,
                                self.session.window_size(),
                                RESIZE_EDGE_DIP,
                            )
                        {
                            if let Some(win) = &self.window {
                                let _ = win.drag_resize_window(to_resize_direction(edge));
                            }
                            false
                        } else if self.session.hit_zone(self.cursor_pos)
                            == mako_ui::HitZone::Caption
                        {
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
        self.sync_ime();
        if self.needs_redraw
            && let Some(w) = &self.window
        {
            w.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if self.session.is_animating() {
            self.idle.set_animating(true, now);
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
                self.idle.set_animating(false, now);
                self.apply_idle_flow(event_loop, now);
            }
        } else {
            self.last_anim_step = None;
            self.idle.set_animating(false, now);
            self.apply_idle_flow(event_loop, now);
        }
    }
}

impl<A: MakoApp> LinuxHost<A> {
    fn apply_idle_flow(&mut self, event_loop: &ActiveEventLoop, now: Instant) {
        if self.idle.should_startup_trim(now) {
            self.idle.mark_startup_trim_done();
        }
        if self.idle.should_release_dib(now) {
            self.release_idle_caches();
        }
        match self.idle.next_deadline() {
            Some(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }
}

fn to_resize_direction(edge: LinuxResizeEdge) -> ResizeDirection {
    match edge {
        LinuxResizeEdge::North => ResizeDirection::North,
        LinuxResizeEdge::South => ResizeDirection::South,
        LinuxResizeEdge::East => ResizeDirection::East,
        LinuxResizeEdge::West => ResizeDirection::West,
        LinuxResizeEdge::NorthEast => ResizeDirection::NorthEast,
        LinuxResizeEdge::NorthWest => ResizeDirection::NorthWest,
        LinuxResizeEdge::SouthEast => ResizeDirection::SouthEast,
        LinuxResizeEdge::SouthWest => ResizeDirection::SouthWest,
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
        WinitKey::Named(NamedKey::ArrowLeft) => mako_ui::Key::ArrowLeft,
        WinitKey::Named(NamedKey::ArrowRight) => mako_ui::Key::ArrowRight,
        WinitKey::Named(NamedKey::Home) => mako_ui::Key::Home,
        WinitKey::Named(NamedKey::End) => mako_ui::Key::End,
        WinitKey::Named(NamedKey::Space) => mako_ui::Key::Character(" ".into()),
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
