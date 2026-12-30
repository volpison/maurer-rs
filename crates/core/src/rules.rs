// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! What an opening, a slab or a location must be like to be possible.

use crate::model::{Opening, Point, Site, Wall};

const SLACK: f64 = 1e-9; // rounding room, so that an exact fit is accepted
const MIN_SIDE: f64 = 0.05;
const TOUCH: f64 = 1e-6; // metres: sides this close to each other touch

/// Whether the opening can be in this wall, beside the others already there.
pub(crate) fn opening_fits(wall: &Wall, opening: &Opening, others: &[Opening]) -> bool {
    if opening.width.min(opening.height) <= 0.0 || opening.sill < 0.0 {
        return false;
    }
    let left = opening.offset - opening.width / 2.0;
    let right = opening.offset + opening.width / 2.0;
    // Huge numbers add up to infinity, which would compare as fitting.
    if !right.is_finite() || left < -SLACK || right > wall.length() + SLACK {
        return false;
    }
    if opening.sill + opening.height > wall.height + SLACK {
        return false;
    }
    !others.iter().any(|other| {
        other.wall_id == opening.wall_id
            && (other.offset - opening.offset).abs() < (other.width + opening.width) / 2.0 - SLACK
    })
}

/// Distance from a point to the segment from a to b.
fn away(point: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let long = dx * dx + dy * dy;
    let share = if long != 0.0 {
        ((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / long
    } else {
        0.0
    };
    let share = share.clamp(0.0, 1.0);
    let far = (point[0] - a[0] - share * dx).hypot(point[1] - a[1] - share * dy);
    // Huge coordinates overflow and cannot be measured: count them as touching.
    if far.is_finite() { far } else { 0.0 }
}

fn turn(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// True when the segments cross or touch.
fn meet(a: Point, b: Point, c: Point, d: Point) -> bool {
    if turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0 {
        return true;
    }
    away(a, c, d)
        .min(away(b, c, d))
        .min(away(c, a, b))
        .min(away(d, a, b))
        <= TOUCH
}

/// Whether these corners, in order, make a slab: three or more, sides that do not cross or touch.
pub(crate) fn outline_possible(corners: &[Point]) -> bool {
    let count = corners.len();
    if count < 3 {
        return false;
    }
    let sides: Vec<(Point, Point)> = (0..count)
        .map(|i| (corners[i], corners[(i + 1) % count]))
        .collect();
    if sides
        .iter()
        .any(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]) < MIN_SIDE)
    {
        return false;
    }
    for i in 0..count {
        for j in i + 1..count {
            let ((a, b), (c, d)) = (sides[i], sides[j]);
            let bad = if j == i + 1 {
                // neighbours share b == c; they must not fold back
                away(d, a, b) <= TOUCH || away(a, c, d) <= TOUCH
            } else if i == 0 && j == count - 1 {
                // here d == a
                away(c, a, b) <= TOUCH || away(b, c, d) <= TOUCH
            } else {
                meet(a, b, c, d)
            };
            if bad {
                return false;
            }
        }
    }
    true
}

pub(crate) fn site_possible(site: &Site) -> bool {
    (-90.0..=90.0).contains(&site.latitude)
        && (-180.0..=180.0).contains(&site.longitude)
        && (-12.0..=14.0).contains(&site.utc_offset)
        && (0.0..=360.0).contains(&site.north)
}
