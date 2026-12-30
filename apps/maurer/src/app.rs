// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! What the mouse and keyboard do, and what is drawn.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use glow::HasContext;
use maurer_geom::Orbit;
use maurer_render::Renderer;
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Theme, WindowId};

use crate::overlay::Overlay;
use crate::paint::{Painter, Words};
use crate::shown::Shown;
use crate::ui::{Contents, Layout, Target, layout, wrap};
use crate::window::GlView;

const NO_VIEW: &str = "The 3D view is not available because the graphics driver is not working.\n\n\
                       Restart the computer or update the graphics driver, then open Maurer again.";
const EMPTY: &str = "Open a .maurer project to see it in 3D.";
const OPEN: &str = "Open…";
const LABEL: &str = "Show up to:";
/// Pixels moved by one notch of the wheel.
const NOTCH: f32 = 40.0;

/// The error text is for a log, not for the user.
pub fn run(file: Option<PathBuf>, created: &Cell<bool>) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|error| error.to_string())?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        file,
        created,
        failure: None,
        screen: None,
        painter: Painter::new()?,
        shown: None,
        problem: None,
        orbit: Orbit::default(),
        frame_next: false,
        upload_next: false,
        list_open: false,
        scroll: 0,
        mouse: None,
        pressed: None,
        dragging: false,
        modifiers: ModifiersState::empty(),
        dirty: true,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|error| error.to_string())?;
    match app.failure {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// The window and everything that lives on its graphics card.
struct Screen {
    /// None when only the interface could be drawn.
    renderer: Option<Renderer>,
    overlay: Overlay,
    view: GlView,
}

struct App<'a> {
    file: Option<PathBuf>,
    created: &'a Cell<bool>,
    failure: Option<String>,
    screen: Option<Screen>,
    painter: Painter,
    shown: Option<Shown>,
    /// Why the last file could not be opened.
    problem: Option<String>,
    orbit: Orbit,
    /// Point the camera at the building once the size of the view is known.
    frame_next: bool,
    /// The mesh changed and the graphics card does not have it yet.
    upload_next: bool,
    list_open: bool,
    scroll: usize,
    /// In logical pixels; None while the mouse is outside the window.
    mouse: Option<(f32, f32)>,
    /// What the left button went down on. A click is press and release on the same.
    pressed: Option<Target>,
    dragging: bool,
    modifiers: ModifiersState,
    /// The picture of the interface must be drawn again.
    dirty: bool,
}

impl App<'_> {
    /// On failure the project already open stays.
    fn open(&mut self, path: &Path) {
        match Shown::open(path) {
            Ok(shown) => {
                self.shown = Some(shown);
                self.problem = None;
                self.frame_next = true;
                self.upload_next = true;
                self.list_open = false;
                self.scroll = 0;
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    fn ask_for_file(&mut self) {
        let Some(screen) = &self.screen else {
            return;
        };
        let picked = rfd::FileDialog::new()
            .add_filter("Maurer project", &["maurer"])
            .set_parent(&screen.view.window)
            .pick_file();
        // The dialog swallows the releases of keys and buttons.
        self.modifiers = ModifiersState::empty();
        self.pressed = None;
        self.dragging = false;
        if let Some(path) = picked {
            self.open(&path);
        }
    }

    fn scale(&self) -> f32 {
        self.screen
            .as_ref()
            .map_or(1.0, |screen| screen.view.window.scale_factor() as f32)
    }

    fn choices(&self) -> (Vec<String>, usize) {
        let Some(shown) = &self.shown else {
            return (Vec::new(), 0);
        };
        let choices = shown.choices();
        let chosen = choices.iter().position(|(top, _)| *top == shown.top);
        let names = choices.into_iter().map(|(_, name)| name).collect();
        (names, chosen.unwrap_or(0))
    }

    /// Where everything is now, and the lines of the problem message.
    fn layout(&self) -> (Layout, Vec<String>) {
        let size = self
            .screen
            .as_ref()
            .map(|screen| screen.view.window.inner_size())
            .unwrap_or_default();
        let scale = self.scale();
        let width = size.width as f32 / scale;
        let problem = self.problem.as_ref().map_or_else(Vec::new, |problem| {
            wrap(problem, width - 16.0, |s| self.painter.width(s))
        });
        let (choices, _) = self.choices();
        let contents = Contents {
            width,
            height: size.height as f32 / scale,
            open_text: self.painter.width(OPEN),
            label_text: self.painter.width(LABEL),
            choice_text: choices
                .iter()
                .map(|name| self.painter.width(name))
                .fold(0.0, f32::max),
            choices: choices.len(),
            list_open: self.list_open,
            scroll: self.scroll,
            status_lines: problem.len() + 1,
        };
        (layout(&contents), problem)
    }

    fn under_mouse(&self) -> Option<Target> {
        let (x, y) = self.mouse?;
        self.layout().0.target(x, y)
    }

    fn press(&mut self) {
        let target = self.under_mouse();
        let in_list = matches!(target, Some(Target::Choice(_) | Target::List));
        // A press outside an open list only closes it.
        if self.list_open && !in_list && target != Some(Target::Levels) {
            self.list_open = false;
            return;
        }
        self.pressed = target;
        self.dragging = target == Some(Target::View);
    }

    fn release(&mut self) {
        let pressed = self.pressed.take();
        self.dragging = false;
        if pressed.is_none() || pressed != self.under_mouse() {
            return;
        }
        match pressed {
            Some(Target::Open) => self.ask_for_file(),
            Some(Target::Levels) => self.list_open = !self.list_open,
            Some(Target::Choice(i)) => {
                self.list_open = false;
                if let Some(shown) = &mut self.shown
                    && let Some((top, _)) = shown.choices().get(i)
                    && *top != shown.top
                {
                    shown.show_up_to(*top);
                    self.upload_next = true;
                }
            }
            _ => {}
        }
    }

    /// Returns whether the interface changed, and not only the view.
    fn wheel(&mut self, pixels: f32) -> bool {
        // A sideways scroll moves nothing.
        if pixels == 0.0 {
            return false;
        }
        match self.under_mouse() {
            Some(Target::View) => {
                self.orbit.zoom(f64::from(pixels));
                self.redraw_view();
                false
            }
            Some(Target::Choice(_) | Target::List) => {
                let (layout, _) = self.layout();
                let first = layout.list.map_or(0, |(_, first)| first);
                self.scroll = if pixels > 0.0 {
                    first.saturating_sub(1)
                } else {
                    first + 1
                };
                true
            }
            _ => false,
        }
    }

    fn draw(&mut self) {
        let (layout, problem) = self.layout();
        let scale = self.scale();
        let (choices, chosen) = self.choices();
        let hover = self.under_mouse();
        let Some(screen) = &mut self.screen else {
            return;
        };
        let size = screen.view.window.inner_size();
        // A minimised window has no size.
        if size.width == 0 || size.height == 0 {
            return;
        }
        let gl = &screen.view.gl;
        if self.dirty {
            let status = self.shown.as_ref().map(Shown::status);
            let message = match (&screen.renderer, &self.shown) {
                (None, _) => Some(NO_VIEW),
                (_, None) => Some(EMPTY),
                _ => None,
            };
            let words = Words {
                open: OPEN,
                label: LABEL,
                choices: &choices,
                chosen,
                problem: &problem,
                status: status.as_deref().unwrap_or("No project open"),
                message,
            };
            let dark = screen.view.window.theme() != Some(Theme::Light);
            // A window larger than the card can hold gets a smaller, stretched picture.
            let (width, height, shrink) = screen.overlay.fit(size.width, size.height);
            if let Some(mut picture) = Pixmap::new(width, height) {
                let scale = scale * shrink;
                self.painter
                    .draw(&mut picture, scale, &layout, &words, hover, dark);
                match screen.overlay.upload(gl, width, height, picture.data()) {
                    Ok(()) => self.dirty = false,
                    Err(error) => eprintln!("{error}"),
                }
            }
        }

        // SAFETY: plain state changes on the current context.
        unsafe {
            gl.viewport(0, 0, size.width as i32, size.height as i32);
            gl.clear_color(41.0 / 255.0, 46.0 / 255.0, 54.0 / 255.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
        let view = layout.view;
        if let Some(renderer) = &mut screen.renderer
            && let Some(shown) = &self.shown
            && view.h > 0.0
        {
            let aspect = f64::from(view.w / view.h);
            if self.frame_next {
                self.orbit.frame(&shown.mesh, aspect);
                self.frame_next = false;
            }
            if self.upload_next {
                renderer.upload(gl, &shown.mesh);
                self.upload_next = false;
            }
            // OpenGL counts rows from the bottom of the window.
            let bottom = size.height as f32 - (view.y + view.h) * scale;
            // SAFETY: as above.
            unsafe {
                gl.viewport(
                    0,
                    bottom.round() as i32,
                    size.width as i32,
                    (view.h * scale).round() as i32,
                );
            }
            renderer.paint(gl, self.orbit.matrix(aspect));
            // SAFETY: as above.
            unsafe { gl.viewport(0, 0, size.width as i32, size.height as i32) };
        }
        screen.overlay.paint(gl);
        screen.view.present();
    }

    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let view = GlView::new(event_loop)?;
        let overlay = Overlay::new(&view.gl)?;
        let renderer = Renderer::new(&view.gl)
            .map_err(|error| eprintln!("3D view could not start: {error}"))
            .ok();
        view.window.request_redraw();
        self.screen = Some(Screen {
            renderer,
            overlay,
            view,
        });
        self.created.set(true);
        if let Some(path) = self.file.take() {
            self.open(&path);
        }
        Ok(())
    }

    /// Draw the interface and the view again.
    fn redraw(&mut self) {
        self.dirty = true;
        self.redraw_view();
    }

    /// Draw the view again, with the picture of the interface as it is.
    fn redraw_view(&self) {
        if let Some(screen) = &self.screen {
            screen.view.window.request_redraw();
        }
    }
}

impl ApplicationHandler for App<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.screen.is_none()
            && let Err(error) = self.start(event_loop)
        {
            self.failure = Some(error);
            event_loop.exit();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => return event_loop.exit(),
            WindowEvent::RedrawRequested => return self.draw(),
            WindowEvent::Resized(size) => {
                if let Some(screen) = &self.screen {
                    screen.view.resize(size.width, size.height);
                }
            }
            WindowEvent::ScaleFactorChanged { .. } | WindowEvent::ThemeChanged(_) => {}
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                return;
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                let command = if cfg!(target_os = "macos") {
                    self.modifiers.super_key()
                } else {
                    self.modifiers.control_key()
                };
                match event.logical_key {
                    Key::Character(c) if command && c.eq_ignore_ascii_case("o") => {
                        self.list_open = false;
                        self.ask_for_file();
                    }
                    Key::Named(NamedKey::Escape) => self.list_open = false,
                    _ => return,
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let before = self.under_mouse();
                let scale = self.scale();
                let now = (position.x as f32 / scale, position.y as f32 / scale);
                if let Some(last) = self.mouse.replace(now)
                    && self.dragging
                {
                    let (x, y) = (now.0 - last.0, now.1 - last.1);
                    self.orbit.drag(f64::from(x), f64::from(y));
                    // The controls change only when the pointer reaches or leaves one.
                    if before == self.under_mouse() {
                        return self.redraw_view();
                    }
                } else if before == self.under_mouse() {
                    return;
                }
            }
            WindowEvent::CursorLeft { .. } => {
                // While the button is held, the pointer may leave and come back.
                if !self.dragging {
                    self.mouse = None;
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => match state {
                ElementState::Pressed => self.press(),
                ElementState::Released => self.release(),
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let pixels = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => lines * NOTCH,
                    MouseScrollDelta::PixelDelta(moved) => moved.y as f32 / self.scale(),
                };
                if !self.wheel(pixels) {
                    return;
                }
            }
            WindowEvent::Focused(false) => {
                self.list_open = false;
                self.pressed = None;
                self.dragging = false;
            }
            _ => return,
        }
        self.redraw();
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(screen) = self.screen.take() {
            if let Some(renderer) = &screen.renderer {
                renderer.destroy(&screen.view.gl);
            }
            screen.overlay.destroy(&screen.view.gl);
        }
    }
}
