// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! What the mouse and keyboard do, and what is drawn.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use glow::HasContext;
use maurer_geom::{Orbit, PlanView, project_mesh};
use maurer_render::Renderer;
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Theme, WindowId};

use crate::overlay::Overlay;
use crate::paint::{Painter, Words};
use crate::plan_paint::Drawing;
use crate::shown::Shown;
use crate::ui::{Contents, Layout, MODES, Mode, Target, layout, wrap};
use crate::window::GlView;

const NO_VIEW: &str = "The 3D view is not available because the graphics driver is not working.\n\n\
                       Restart the computer or update the graphics driver, then open Maurer again.";
const EMPTY: &str = "Open a .maurer project to see it.";
const OPEN: &str = "Open…";
const MODE_NAMES: [&str; 3] = ["Plan", "3D", "Side by side"];
const LABEL: &str = "Level:";
const HIDE: &str = "Hide upper levels";
/// Pixels moved by one notch of the wheel.
const NOTCH: f32 = 40.0;
/// The plan zooms by 120 units for one notch, as in the Python program.
const PLAN_WHEEL: f32 = 120.0 / NOTCH;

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
        mode: Mode::default(),
        plan_view: PlanView::new(0.0, 0.0),
        plan_size: None,
        frame_next: false,
        upload_next: false,
        list_open: false,
        scroll: 0,
        mouse: None,
        pressed: None,
        dragging: None,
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
    mode: Mode,
    plan_view: PlanView,
    /// The size the plan was last shown at; None until a new project is centred.
    plan_size: Option<(f32, f32)>,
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
    /// The space being turned or panned, and the button that started it.
    dragging: Option<(MouseButton, Target)>,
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
                self.plan_size = None;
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
        self.dragging = None;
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
        self.shown
            .as_ref()
            .map_or_else(Default::default, |shown| (shown.choices(), shown.chosen()))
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
            mode: self.mode,
            open_text: self.painter.width(OPEN),
            mode_texts: MODE_NAMES.map(|name| self.painter.width(name)),
            label_text: self.painter.width(LABEL),
            choice_text: choices
                .iter()
                .map(|name| self.painter.width(name))
                .fold(0.0, f32::max),
            hide_text: self.painter.width(HIDE),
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
        if target == Some(Target::View) && self.dragging.is_none() {
            self.dragging = Some((MouseButton::Left, Target::View));
        }
    }

    fn release(&mut self) {
        let pressed = self.pressed.take();
        self.end_drag(MouseButton::Left);
        if pressed.is_none() || pressed != self.under_mouse() {
            return;
        }
        match pressed {
            Some(Target::Open) => self.ask_for_file(),
            Some(Target::Levels) => self.list_open = !self.list_open,
            Some(Target::Choice(i)) => {
                self.list_open = false;
                if let Some(shown) = &mut self.shown
                    && shown.choose(i)
                {
                    self.upload_next = true;
                }
            }
            Some(Target::Show(mode)) => self.mode = mode,
            Some(Target::HideUpper) => self.toggle_upper(),
            _ => {}
        }
    }

    /// Releasing one button leaves a drag made with another one going.
    fn end_drag(&mut self, button: MouseButton) {
        self.dragging = self.dragging.filter(|&(by, _)| by != button);
    }

    fn toggle_upper(&mut self) {
        if let Some(shown) = &mut self.shown {
            shown.toggle_upper();
            self.upload_next = true;
        }
    }

    /// The pointer, from the top left corner of the plan.
    fn on_plan(&self) -> Option<[f64; 2]> {
        let pane = self.layout().0.plan?;
        let (x, y) = self.mouse?;
        Some([f64::from(x - pane.x), f64::from(y - pane.y)])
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
            Some(Target::Plan) => {
                // The view or the window may have changed since the last draw.
                if let Some(pane) = self.layout().0.plan {
                    self.place_plan(pane.w, pane.h);
                }
                if let Some(pointer) = self.on_plan() {
                    self.plan_view.zoom(pointer, f64::from(pixels * PLAN_WHEEL));
                }
                true // the plan is part of the interface picture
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

    /// Centre a new project; after that keep what is in the middle of the plan there.
    fn place_plan(&mut self, width: f32, height: f32) {
        let Some(shown) = &self.shown else {
            return;
        };
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        match self.plan_size.replace((width, height)) {
            None => {
                let (width, height) = (f64::from(width), f64::from(height));
                self.plan_view = PlanView::centred(&shown.project, width, height);
            }
            Some((old_width, old_height)) => self.plan_view.pan([
                f64::from(width - old_width) / 2.0,
                f64::from(height - old_height) / 2.0,
            ]),
        }
    }

    fn draw(&mut self) {
        let (layout, problem) = self.layout();
        let scale = self.scale();
        let (choices, chosen) = self.choices();
        let hover = self.under_mouse();
        let size = self
            .screen
            .as_ref()
            .map(|screen| screen.view.window.inner_size())
            .unwrap_or_default();
        // A minimised window has no size.
        if size.width == 0 || size.height == 0 {
            return;
        }
        if let Some(pane) = layout.plan {
            self.place_plan(pane.w, pane.h);
        }
        let Some(screen) = &mut self.screen else {
            return;
        };
        let gl = &screen.view.gl;
        if self.dirty {
            let status = self.shown.as_ref().map(Shown::status);
            let message = match (&screen.renderer, &self.shown, layout.view) {
                (_, None, _) if screen.renderer.is_some() => Some((EMPTY, layout.body)),
                (None, None, _) => Some((NO_VIEW, layout.body)),
                (None, _, Some(view)) => Some((NO_VIEW, view)),
                _ => None,
            };
            let plan = layout
                .plan
                .zip(self.shown.as_ref())
                .map(|(pane, shown)| Drawing {
                    plan: &shown.plan,
                    view: self.plan_view,
                    site: shown.project.site.as_ref(),
                    width: pane.w,
                    height: pane.h,
                });
            let words = Words {
                open: OPEN,
                modes: MODE_NAMES,
                mode: self.mode,
                label: LABEL,
                hide: HIDE,
                hidden: self.shown.as_ref().is_some_and(Shown::hides_upper),
                choices: &choices,
                chosen,
                problem: &problem,
                status: status.as_deref().unwrap_or("No project open"),
                message,
                plan,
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
        if let Some(view) = layout.view
            && let Some(renderer) = &mut screen.renderer
            && let Some(shown) = &self.shown
            && view.w > 0.0
            && view.h > 0.0
        {
            let aspect = f64::from(view.w / view.h);
            if self.frame_next {
                // All of the building, even if upper levels are hidden by now.
                self.orbit
                    .frame(&project_mesh(&shown.project, None), aspect);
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
                    (view.x * scale).round() as i32,
                    bottom.round() as i32,
                    (view.w * scale).round() as i32,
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
                    Key::Character(c) if !command && c.eq_ignore_ascii_case("h") => {
                        self.toggle_upper();
                    }
                    Key::Character(c) if !command => {
                        match ["1", "2", "3"].iter().position(|key| *key == c.as_str()) {
                            Some(i) => self.mode = MODES[i],
                            None => return,
                        }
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
                    && let Some((_, dragged)) = self.dragging
                {
                    let (x, y) = (f64::from(now.0 - last.0), f64::from(now.1 - last.1));
                    if dragged == Target::Plan {
                        self.plan_view.pan([x, y]);
                    } else {
                        self.orbit.drag(x, y);
                        // The controls change only when the pointer reaches or leaves one.
                        if before == self.under_mouse() {
                            return self.redraw_view();
                        }
                    }
                } else if before == self.under_mouse() {
                    return;
                }
            }
            WindowEvent::CursorLeft { .. } => {
                // While the button is held, the pointer may leave and come back.
                if self.dragging.is_none() {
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
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Middle,
                ..
            } => {
                if state == ElementState::Released {
                    self.end_drag(MouseButton::Middle);
                } else if self.dragging.is_none() && self.under_mouse() == Some(Target::Plan) {
                    self.dragging = Some((MouseButton::Middle, Target::Plan));
                }
                return;
            }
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
                self.dragging = None;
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
