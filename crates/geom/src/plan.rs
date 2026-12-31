// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The 2D plan: what is on one level, and how the plan is panned and zoomed.
//!
//! Shapes are in plan metres with y pointing up. The screen is in pixels with y
//! pointing down.

use glam::DVec2;
use maurer_core::model::{Level, Opening, OpeningKind, Point, Project, Wall};

use crate::joints::outlines;
use crate::rooms::{Room, find_rooms, names_in};
use crate::solids::footprint;

const START_SCALE: f64 = 50.0; // pixels per metre
const MIN_SCALE: f64 = 5.0;
const MAX_SCALE: f64 = 400.0;
/// The grid lines are never closer than this, in pixels.
const MIN_SPACING: f64 = 20.0;
/// Space left around the building when it is fitted in the plan, in pixels.
const MARGIN: f64 = 40.0;
/// How much one unit of wheel movement zooms; a notch is 120 units.
const WHEEL: f64 = 1.0015;
/// A Bezier curve with its handles this long draws a quarter circle.
const QUARTER: f64 = 0.5523;

/// Where the plan is on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanView {
    /// Pixels per metre.
    pub scale: f64,
    /// Screen position of plan (0, 0).
    pub origin: Point,
    /// How far out the wheel can zoom: further for a building that needs it to fit.
    min_scale: f64,
}

/// The screen positions of the grid lines.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    /// Upright lines.
    pub xs: Vec<f64>,
    /// Level lines.
    pub ys: Vec<f64>,
}

impl PlanView {
    /// The view a plan of this size starts with: (0, 0) near the lower left.
    pub fn new(width: f64, height: f64) -> Self {
        Self {
            scale: START_SCALE,
            origin: [width * 0.2, height * 0.8],
            min_scale: MIN_SCALE,
        }
    }

    /// The building in the middle, zoomed out if it would not fit at the usual scale.
    /// All levels count, so that choosing another one does not move the plan.
    pub fn centred(project: &Project, width: f64, height: f64) -> Self {
        let corners = project
            .walls
            .iter()
            .flat_map(|wall| [wall.start, wall.end])
            .chain(project.slabs.iter().flat_map(|slab| slab.outline.clone()));
        let (mut low, mut high) = (DVec2::INFINITY, DVec2::NEG_INFINITY);
        for corner in corners.map(DVec2::from) {
            (low, high) = (low.min(corner), high.max(corner));
        }
        if low.x > high.x {
            return Self::new(width, height); // nothing to centre
        }
        let size = (high - low).max(DVec2::splat(1.0));
        let room = DVec2::new(width, height) - DVec2::splat(2.0 * MARGIN);
        let scale = (room.max(DVec2::ONE) / size).min_element().min(START_SCALE);
        let middle = (low + high) / 2.0;
        Self {
            scale,
            origin: [
                width / 2.0 - middle.x * scale,
                height / 2.0 + middle.y * scale,
            ],
            min_scale: scale.min(MIN_SCALE),
        }
    }

    pub fn to_screen(&self, [x, y]: Point) -> Point {
        [
            self.origin[0] + x * self.scale,
            self.origin[1] - y * self.scale,
        ]
    }

    pub fn to_plan(&self, [x, y]: Point) -> Point {
        [
            (x - self.origin[0]) / self.scale,
            (self.origin[1] - y) / self.scale,
        ]
    }

    /// Move the plan by a distance in pixels.
    pub fn pan(&mut self, [dx, dy]: Point) {
        self.origin = [self.origin[0] + dx, self.origin[1] + dy];
    }

    /// Zoom by a wheel movement, keeping what is under the pointer in place.
    pub fn zoom(&mut self, pointer: Point, wheel: f64) {
        let before = self.to_plan(pointer);
        self.scale = (self.scale * WHEEL.powf(wheel)).clamp(self.min_scale, MAX_SCALE);
        let after = self.to_screen(before);
        self.pan([pointer[0] - after[0], pointer[1] - after[1]]);
    }

    /// Lines every metre, or every 5 m when zoomed far out; further out than the
    /// wheel usually goes, every 50 m, 500 m and so on.
    pub fn grid(&self, width: f64, height: f64) -> Grid {
        let mut step = if self.scale >= 12.0 { 1.0 } else { 5.0 };
        while step * self.scale < MIN_SPACING {
            step *= 10.0;
        }
        let [left, top] = self.to_plan([0.0, 0.0]);
        let [right, bottom] = self.to_plan([width, height]);
        let lines = |from: f64, to: f64| {
            let (first, last) = ((from / step).ceil() as i64, (to / step).floor() as i64);
            (first..=last).map(move |i| i as f64 * step)
        };
        Grid {
            xs: lines(left, right)
                .map(|x| self.to_screen([x, 0.0])[0])
                .collect(),
            ys: lines(bottom, top)
                .map(|y| self.to_screen([0.0, y])[1])
                .collect(),
        }
    }
}

/// How a door or window looks on the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub opening_id: i64,
    /// The hole in the wall.
    pub frame: [Point; 4],
    pub detail: Detail,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Detail {
    /// The glass: a line along the middle of the frame.
    Window { glass: [Point; 2] },
    /// A leaf hinged at the side nearer the wall start, and its swing: a cubic
    /// Bezier curve from the closed position to the tip of the open leaf.
    Door { leaf: [Point; 2], swing: [Point; 4] },
}

fn symbol(wall: &Wall, opening: &Opening) -> Symbol {
    let start = DVec2::from(wall.start);
    let step = (DVec2::from(wall.end) - start) / wall.length();
    let left = start + step * (opening.offset - opening.width / 2.0);
    let right = start + step * (opening.offset + opening.width / 2.0);
    let frame = footprint(&Wall {
        start: left.into(),
        end: right.into(),
        ..wall.clone()
    });
    let middle = |a: DVec2, b: DVec2| Point::from((a + b) / 2.0);
    let detail = match opening.kind {
        OpeningKind::Window => Detail::Window {
            glass: [middle(frame[0], frame[3]), middle(frame[1], frame[2])],
        },
        OpeningKind::Door => {
            let (hinge, closed) = (left, right);
            let tip = hinge + (closed - hinge).perp();
            let corner = closed + tip - hinge;
            Detail::Door {
                leaf: [hinge.into(), tip.into()],
                swing: [
                    closed,
                    closed.lerp(corner, QUARTER),
                    tip.lerp(corner, QUARTER),
                    tip,
                ]
                .map(Point::from),
            }
        }
    };
    Symbol {
        opening_id: opening.id,
        frame: frame.map(Point::from),
        detail,
    }
}

/// A room and the name it shows, if it was given one.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedRoom {
    pub room: Room,
    pub name: Option<String>,
}

/// What the plan of one level shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    pub rooms: Vec<NamedRoom>,
    pub slabs: Vec<Vec<Point>>,
    /// The walls of the level below, to line walls up with.
    pub below: Vec<Vec<Point>>,
    pub walls: Vec<Vec<Point>>,
    pub openings: Vec<Symbol>,
}

/// From the lowest to the highest; levels of equal elevation are ordered by ID.
pub fn levels_in_order(project: &Project) -> Vec<&Level> {
    let mut levels: Vec<_> = project.levels.iter().collect();
    // Adding zero turns -0.0 into 0.0, which total_cmp would otherwise put first.
    levels.sort_by(|a, b| {
        let (low, high) = (a.elevation + 0.0, b.elevation + 0.0);
        low.total_cmp(&high).then(a.id.cmp(&b.id))
    });
    levels
}

fn level_below(project: &Project, level_id: i64) -> Option<i64> {
    let levels = levels_in_order(project);
    let here = levels.iter().position(|level| level.id == level_id)?;
    here.checked_sub(1).map(|under| levels[under].id)
}

pub fn plan(project: &Project, level_id: i64) -> Plan {
    let shapes = outlines(project);
    let walls_of = |level| {
        project
            .walls
            .iter()
            .filter(move |wall| wall.level_id == level)
    };
    let outline = |wall: &Wall| {
        shapes
            .get(&wall.id)
            .map(|shape| shape.iter().map(|&p| Point::from(p)).collect::<Vec<_>>())
    };
    Plan {
        rooms: find_rooms(&walls_of(level_id).collect::<Vec<_>>())
            .into_iter()
            .map(|room| NamedRoom {
                name: names_in(project, level_id, &room)
                    .first()
                    .map(|name| name.name.clone()),
                room,
            })
            .collect(),
        slabs: project
            .slabs
            .iter()
            .filter(|slab| slab.level_id == level_id)
            .map(|slab| slab.outline.clone())
            .collect(),
        below: level_below(project, level_id)
            .into_iter()
            .flat_map(walls_of)
            .filter_map(outline)
            .collect(),
        walls: walls_of(level_id).filter_map(outline).collect(),
        openings: walls_of(level_id)
            .flat_map(|wall| {
                project
                    .openings_of(wall.id)
                    .into_iter()
                    .map(|opening| symbol(wall, opening))
            })
            .collect(),
    }
}

/// The arrow to true north, in the top right corner of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct NorthArrow {
    /// Screen positions.
    pub arrow: [Point; 4],
    /// Screen position of the middle of the letter N, which stays upright.
    pub letter: Point,
}

/// `north` is in degrees clockwise from the top of the plan.
pub fn north_arrow(width: f64, north: f64) -> NorthArrow {
    let centre = DVec2::new(width - 34.0, 38.0);
    // On the screen, with y down, this turns clockwise.
    let turn = DVec2::from_angle(north.to_radians());
    let place = |x, y| Point::from(centre + turn.rotate(DVec2::new(x, y)));
    NorthArrow {
        arrow: [
            place(0.0, -16.0),
            place(6.0, 12.0),
            place(0.0, 6.0),
            place(-6.0, 12.0),
        ],
        letter: place(0.0, -26.0),
    }
}
