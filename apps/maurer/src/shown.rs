// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The open project and what is shown of it.

use std::path::Path;

use maurer_core::model::Project;
use maurer_geom::{Vertex, project_mesh};

pub struct Shown {
    pub name: String,
    pub project: Project,
    /// Levels above this elevation are hidden.
    pub top: Option<f64>,
    pub mesh: Vec<Vertex>,
}

impl Shown {
    /// The error is the text for the user.
    pub fn open(path: &Path) -> Result<Self, String> {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        match maurer_core::load(path) {
            Ok(project) => {
                let mesh = project_mesh(&project, None);
                Ok(Self {
                    name,
                    project,
                    top: None,
                    mesh,
                })
            }
            Err(error) => Err(format!("{name} was not opened. {error}")),
        }
    }

    pub fn show_up_to(&mut self, top: Option<f64>) {
        self.top = top;
        self.mesh = project_mesh(&self.project, top);
    }

    /// The choices of "Show up to:", from the bottom: all levels first.
    pub fn choices(&self) -> Vec<(Option<f64>, String)> {
        let mut levels: Vec<_> = self
            .project
            .levels
            .iter()
            .map(|level| (Some(level.elevation), level.name.clone()))
            .collect();
        levels.sort_by(|a, b| a.0.unwrap_or(0.0).total_cmp(&b.0.unwrap_or(0.0)));
        levels.insert(0, (None, "All levels".to_owned()));
        levels
    }

    pub fn status(&self) -> String {
        let visible = |level_id| {
            self.project.levels.iter().any(|level| {
                level.id == level_id && self.top.is_none_or(|top| level.elevation <= top)
            })
        };
        let shown = self
            .project
            .walls
            .iter()
            .filter(|wall| visible(wall.level_id))
            .count();
        format!(
            "{}: {shown} of {} walls shown",
            self.name,
            self.project.walls.len()
        )
    }
}
