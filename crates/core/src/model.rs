// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The building. Lengths are in metres; elements refer to each other by ID.

use serde_json::{Map, Value};

pub type Point = [f64; 2];

/// Fields of the file that this version does not know, kept so that nothing is lost.
pub type Extra = Map<String, Value>;

#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    pub id: i64,
    pub name: String,
    pub elevation: f64,
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub id: i64,
    pub level_id: i64,
    pub start: Point,
    pub end: Point,
    pub thickness: f64,
    pub height: f64,
    pub extra: Extra,
}

impl Wall {
    pub fn length(&self) -> f64 {
        (self.end[0] - self.start[0]).hypot(self.end[1] - self.start[1])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningKind {
    Door,
    Window,
}

/// A door or window cut into a wall.
#[derive(Debug, Clone, PartialEq)]
pub struct Opening {
    pub id: i64,
    pub wall_id: i64,
    pub kind: OpeningKind,
    /// From the wall start to the middle of the opening.
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    /// From the foot of the wall.
    pub sill: f64,
    pub extra: Extra,
}

/// A flat floor or roof. Its top is at the elevation of its level.
#[derive(Debug, Clone, PartialEq)]
pub struct Slab {
    pub id: i64,
    pub level_id: i64,
    /// The corners, in order; the sides do not cross.
    pub outline: Vec<Point>,
    pub thickness: f64,
    pub extra: Extra,
}

/// A name pinned to a spot; it belongs to the room that holds the spot.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomName {
    pub id: i64,
    pub level_id: i64,
    pub at: Point,
    pub name: String,
    pub extra: Extra,
}

/// Where the building stands and which way it faces.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    /// Degrees, north is positive.
    pub latitude: f64,
    /// Degrees, east is positive.
    pub longitude: f64,
    /// Hours from UTC of the local clock.
    pub utc_offset: f64,
    /// Degrees clockwise from the top of the plan to true north.
    pub north: f64,
    pub extra: Extra,
}

/// Elements are kept in the order of the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Project {
    pub levels: Vec<Level>,
    pub walls: Vec<Wall>,
    pub openings: Vec<Opening>,
    pub slabs: Vec<Slab>,
    pub room_names: Vec<RoomName>,
    pub site: Option<Site>,
    pub next_id: i64,
    pub extra: Extra,
    pub building_extra: Extra,
}

impl Project {
    /// The doors and windows of one wall, from its start to its end.
    pub fn openings_of(&self, wall_id: i64) -> Vec<&Opening> {
        let mut found: Vec<&Opening> = self
            .openings
            .iter()
            .filter(|opening| opening.wall_id == wall_id)
            .collect();
        found.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        found
    }
}
