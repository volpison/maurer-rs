// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The window: an Open button, the level to show, the 3D view and a status line.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui;
use eframe::egui_glow::CallbackFn;
use maurer_core::model::Project;
use maurer_geom::{Orbit, Vertex, project_mesh};
use maurer_render::Renderer;

const NO_VIEW: &str = "The 3D view is not available because the graphics driver is not working.\n\n\
                       Restart the computer or update the graphics driver, then open Maurer again.";

/// An open project and what is shown of it.
struct Shown {
    name: String,
    project: Project,
    /// Levels above this elevation are hidden.
    top: Option<f64>,
    mesh: Arc<Vec<Vertex>>,
}

impl Shown {
    fn rebuild(&mut self) {
        self.mesh = Arc::new(project_mesh(&self.project, self.top));
    }

    fn walls_shown(&self) -> usize {
        let visible = |level_id| {
            self.project.levels.iter().any(|level| {
                level.id == level_id && self.top.is_none_or(|top| level.elevation <= top)
            })
        };
        self.project
            .walls
            .iter()
            .filter(|wall| visible(wall.level_id))
            .count()
    }
}

/// Shared with the paint callback, which runs after the interface is laid out.
struct Scene {
    renderer: Renderer,
    /// A mesh waiting to be sent to the graphics card.
    pending: Option<Arc<Vec<Vertex>>>,
}

pub struct App {
    scene: Option<Arc<Mutex<Scene>>>,
    shown: Option<Shown>,
    /// Why the last file could not be opened.
    problem: Option<String>,
    orbit: Orbit,
    /// Point the camera at the building once the size of the view is known.
    frame_next: bool,
}

impl App {
    pub fn new(creation: &eframe::CreationContext<'_>, file: Option<PathBuf>) -> Self {
        let scene = creation.gl.as_ref().and_then(|gl| {
            Renderer::new(gl)
                .map_err(|error| eprintln!("3D view could not start: {error}"))
                .ok()
                .map(|renderer| {
                    Arc::new(Mutex::new(Scene {
                        renderer,
                        pending: None,
                    }))
                })
        });
        let mut app = Self {
            scene,
            shown: None,
            problem: None,
            orbit: Orbit::default(),
            frame_next: false,
        };
        if let Some(path) = file {
            app.open(&path);
        }
        app
    }

    /// On failure the project already open stays.
    fn open(&mut self, path: &Path) {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        match maurer_core::load(path) {
            Ok(project) => {
                let mut shown = Shown {
                    name,
                    project,
                    top: None,
                    mesh: Arc::default(),
                };
                shown.rebuild();
                self.send(&shown);
                self.shown = Some(shown);
                self.problem = None;
                self.frame_next = true;
            }
            Err(error) => self.problem = Some(format!("{name} was not opened. {error}")),
        }
    }

    fn send(&self, shown: &Shown) {
        if let Some(scene) = &self.scene
            && let Ok(mut scene) = scene.lock()
        {
            scene.pending = Some(shown.mesh.clone());
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, frame: &eframe::Frame) {
        let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
        let pressed = ui.input_mut(|input| input.consume_shortcut(&shortcut));
        ui.horizontal(|ui| {
            if ui.button("Open…").clicked() || pressed {
                let picked = rfd::FileDialog::new()
                    .add_filter("Maurer project", &["maurer"])
                    .set_parent(frame)
                    .pick_file();
                if let Some(path) = picked {
                    self.open(&path);
                }
            }
            let mut changed = false;
            if let Some(shown) = &mut self.shown {
                let mut levels: Vec<_> = shown
                    .project
                    .levels
                    .iter()
                    .map(|level| (level.elevation, level.name.clone()))
                    .collect();
                levels.sort_by(|a, b| a.0.total_cmp(&b.0));
                let chosen = levels
                    .iter()
                    .find(|(elevation, _)| Some(*elevation) == shown.top)
                    .map_or("All levels", |(_, name)| name);
                let before = shown.top;
                ui.label("Show up to:");
                egui::ComboBox::from_id_salt("top")
                    .selected_text(chosen)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut shown.top, None, "All levels");
                        for (elevation, name) in &levels {
                            ui.selectable_value(&mut shown.top, Some(*elevation), name);
                        }
                    });
                changed = shown.top != before;
                if changed {
                    shown.rebuild();
                }
            }
            if changed && let Some(shown) = &self.shown {
                self.send(shown);
            }
        });
    }

    fn status(&self, ui: &mut egui::Ui) {
        if let Some(problem) = &self.problem {
            ui.colored_label(ui.visuals().error_fg_color, problem);
        }
        ui.label(match &self.shown {
            Some(shown) => format!(
                "{}: {} of {} walls shown",
                shown.name,
                shown.walls_shown(),
                shown.project.walls.len()
            ),
            None => "No project open".to_owned(),
        });
    }

    fn view(&mut self, ui: &mut egui::Ui) {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        ui.painter()
            .rect_filled(rect, 0.0, egui::Color32::from_rgb(41, 46, 54));
        let say = |ui: &egui::Ui, text: &str| {
            let font = egui::FontId::proportional(16.0);
            let colour = egui::Color32::LIGHT_GRAY;
            let text = ui
                .painter()
                .layout(text.to_owned(), font, colour, rect.width() * 0.8);
            ui.painter()
                .galley(rect.center() - text.size() / 2.0, text, colour);
        };
        let Some(scene) = &self.scene else {
            return say(ui, NO_VIEW);
        };
        if self.shown.is_none() {
            return say(ui, "Open a .maurer project to see it in 3D.");
        }
        let aspect = f64::from(rect.width() / rect.height().max(1.0));
        if self.frame_next
            && let Some(shown) = &self.shown
        {
            self.orbit.frame(&shown.mesh, aspect);
            self.frame_next = false;
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            let moved = response.drag_delta();
            self.orbit.drag(f64::from(moved.x), f64::from(moved.y));
        }
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta().y);
            self.orbit.zoom(f64::from(scroll));
        }
        let matrix = self.orbit.matrix(aspect);
        let scene = scene.clone();
        ui.painter().add(egui::PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |_, painter| {
                if let Ok(mut scene) = scene.lock() {
                    if let Some(mesh) = scene.pending.take() {
                        scene.renderer.upload(painter.gl(), &mesh);
                    }
                    scene.renderer.paint(painter.gl(), matrix);
                }
            })),
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui, frame));
        egui::Panel::bottom("status").show(ui, |ui| self.status(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.view(ui));
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if let (Some(gl), Some(scene)) = (gl, &self.scene)
            && let Ok(scene) = scene.lock()
        {
            scene.renderer.destroy(gl);
        }
    }
}
