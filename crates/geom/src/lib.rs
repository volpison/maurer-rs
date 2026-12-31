// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The shape of the building in space, without any window or graphics code.
//! Plan (x, y) maps to 3D (x, y) with z pointing up.

mod camera;
mod joints;
mod plan;
mod rooms;
mod solids;

pub use camera::{FIELD_OF_VIEW, Orbit, framing_distance, view_projection};
pub use joints::outlines;
pub use plan::{
    Detail, Grid, NamedRoom, NorthArrow, Plan, PlanView, Symbol, levels_in_order, north_arrow, plan,
};
pub use rooms::{Room, find_rooms, names_in};
pub use solids::{Vertex, project_mesh, slab_mesh, wall_mesh};
