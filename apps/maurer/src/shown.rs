// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The open project and what is shown of it.

use std::path::Path;

use maurer_core::model::Project;
use maurer_geom::{Plan, Vertex, levels_in_order, plan, project_mesh};

pub struct Shown {
    pub name: String,
    pub project: Project,
    /// The level on the plan.
    pub level: i64,
    /// Whether the 3D view stops at that level.
    hide_upper: bool,
    pub plan: Plan,
    pub mesh: Vec<Vertex>,
}

impl Shown {
    /// The error is the text for the user.
    pub fn open(path: &Path) -> Result<Self, String> {
        let name = path.file_name().unwrap_or(path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        match maurer_core::load(path) {
            Ok(project) => {
                let level = levels_in_order(&project)
                    .first()
                    .map_or(0, |level| level.id);
                Ok(Self {
                    name,
                    level,
                    hide_upper: false,
                    plan: plan(&project, level),
                    mesh: project_mesh(&project, None),
                    project,
                })
            }
            Err(error) => Err(format!("{name} was not opened. {error}")),
        }
    }

    /// The names of the levels, from the lowest.
    pub fn choices(&self) -> Vec<String> {
        let levels = levels_in_order(&self.project);
        levels.iter().map(|level| level.name.clone()).collect()
    }

    /// The place of the level on the plan among the choices.
    pub fn chosen(&self) -> usize {
        let levels = levels_in_order(&self.project);
        let found = levels.iter().position(|level| level.id == self.level);
        found.unwrap_or(0)
    }

    pub fn hides_upper(&self) -> bool {
        self.hide_upper
    }

    /// Returns whether the mesh changed.
    pub fn choose(&mut self, choice: usize) -> bool {
        let Some(id) = levels_in_order(&self.project).get(choice).map(|l| l.id) else {
            return false;
        };
        if id == self.level {
            return false;
        }
        self.level = id;
        self.plan = plan(&self.project, id);
        if self.hide_upper {
            self.mesh = project_mesh(&self.project, self.top());
        }
        self.hide_upper
    }

    pub fn toggle_upper(&mut self) {
        self.hide_upper = !self.hide_upper;
        self.mesh = project_mesh(&self.project, self.top());
    }

    /// Levels above this elevation are not in the 3D view.
    fn top(&self) -> Option<f64> {
        let level = self.project.levels.iter().find(|l| l.id == self.level);
        level.filter(|_| self.hide_upper).map(|l| l.elevation)
    }

    pub fn status(&self) -> String {
        let top = self.top();
        let visible = |level_id| {
            self.project
                .levels
                .iter()
                .any(|level| level.id == level_id && top.is_none_or(|top| level.elevation <= top))
        };
        let shown = self
            .project
            .walls
            .iter()
            .filter(|wall| visible(wall.level_id))
            .count();
        format!(
            "{}: {shown} of {} walls shown in 3D",
            self.name,
            self.project.walls.len()
        )
    }
}
