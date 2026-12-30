// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The plan outline of each wall where walls meet.
//!
//! Walls that share an end are mitred. A wall that ends on the middle of another
//! one stops at its face. Walls that merely cross are left as they are.
//!
//! A cut never reaches half way along a wall, so that a short wall keeps a shape
//! that can be drawn and selected. Where it would, that end is left as it was.

use std::collections::HashMap;

use glam::DVec2;
use maurer_core::model::{Project, Wall};

const SAME: f64 = 1e-6;
/// A corner further out than this many half thicknesses is left square.
const SPIKE: f64 = 4.0;

/// Where the line p + t*d meets the line q + s*e, or None when parallel.
fn meet(p: DVec2, d: DVec2, q: DVec2, e: DVec2) -> Option<DVec2> {
    let turn = d.perp_dot(e);
    (turn.abs() >= SAME).then(|| p + d * ((q - p).perp_dot(e) / turn))
}

/// The part of a polygon where distance (one value per corner) is not negative.
pub(crate) fn clip(polygon: &[DVec2], distance: impl Fn(DVec2) -> f64) -> Vec<DVec2> {
    let mut kept = Vec::new();
    for (i, &point) in polygon.iter().enumerate() {
        let next = polygon[(i + 1) % polygon.len()];
        let (here, there) = (distance(point), distance(next));
        if here >= 0.0 {
            kept.push(point);
        }
        if (here >= 0.0) != (there >= 0.0) {
            kept.push(point + (next - point) * (here / (here - there)));
        }
    }
    kept
}

/// One end of a wall, seen from that end looking along the wall.
struct End {
    point: DVec2,
    away: DVec2,
    length: f64,
    half: f64,
    left: DVec2,
    right: DVec2,
    /// Whether the outline passes through the shared point.
    node: bool,
}

impl End {
    fn new(wall: &Wall, at_start: bool) -> Self {
        let (here, there) = if at_start {
            (wall.start, wall.end)
        } else {
            (wall.end, wall.start)
        };
        let point = DVec2::from(here);
        let along = DVec2::from(there) - point;
        let length = along.length();
        let away = along / length;
        let half = wall.thickness / 2.0;
        let side = away.perp() * half;
        Self {
            point,
            away,
            length,
            half,
            left: point + side,
            right: point - side,
            node: false,
        }
    }

    /// Whether cutting back to this corner leaves more than the far half of the wall.
    fn room_for(&self, corner: DVec2) -> bool {
        (corner - self.point).dot(self.away) < self.length / 2.0 - SAME
    }
}

fn mitre(ends: &mut [End], group: &mut [usize]) {
    let angle = |end: &End| end.away.y.atan2(end.away.x);
    group.sort_by(|&a, &b| angle(&ends[a]).total_cmp(&angle(&ends[b])));
    for k in 0..group.len() {
        let (i, j) = (group[k], group[(k + 1) % group.len()]);
        let (first, second) = (&ends[i], &ends[j]);
        let limit = SPIKE * first.half.max(second.half);
        let corner = meet(first.left, first.away, second.right, second.away).filter(|&corner| {
            (corner - first.point).length() <= limit
                && first.room_for(corner)
                && second.room_for(corner)
        });
        if let Some(corner) = corner {
            ends[i].left = corner;
            ends[j].right = corner;
        }
    }
    for &i in group.iter() {
        ends[i].node = group.len() > 2;
    }
}

/// The faces (point, outward normal) that this end of a wall has to stop at.
fn faces(walls: &[Wall], wall: &Wall, end: &End) -> Vec<(DVec2, DVec2)> {
    let mut found = Vec::new();
    for other in walls {
        if other.level_id != wall.level_id || other.id == wall.id {
            continue;
        }
        let start = DVec2::from(other.start);
        let line = DVec2::from(other.end) - start;
        let size = line.length();
        let along = line / size;
        let offset = end.point - start;
        let reach = offset.dot(along);
        // Only the walls on whose middle this end lies.
        if reach <= SAME || reach >= size - SAME || along.perp_dot(offset).abs() > SAME {
            continue;
        }
        let lean = along.perp().dot(end.away);
        if lean.abs() < SAME {
            continue; // running along the other wall
        }
        let normal = along.perp() * lean.signum();
        let face = end.point + normal * other.thickness / 2.0;
        let side = end.away.perp() * end.half;
        let fits = [side, -side].into_iter().all(|shift| {
            meet(end.point + shift, end.away, face, along).is_some_and(|cut| end.room_for(cut))
        });
        if fits {
            found.push((face, normal));
        }
    }
    found
}

/// Counter-clockwise plan polygons, by wall ID.
pub fn outlines(project: &Project) -> HashMap<i64, Vec<DVec2>> {
    let walls = &project.walls;
    // Two ends for each wall: its start, then its end.
    let mut ends: Vec<End> = walls
        .iter()
        .flat_map(|wall| [End::new(wall, true), End::new(wall, false)])
        .collect();
    let mut groups: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for (i, end) in ends.iter().enumerate() {
        let spot = end.point / SAME;
        let key = (
            walls[i / 2].level_id,
            spot.x.round_ties_even() as i64,
            spot.y.round_ties_even() as i64,
        );
        groups.entry(key).or_default().push(i);
    }
    for group in groups.values_mut() {
        if group.len() > 1 {
            mitre(&mut ends, group);
        }
    }

    let mut result = HashMap::new();
    for (wall, pair) in walls.iter().zip(ends.chunks(2)) {
        let (start, end) = (&pair[0], &pair[1]);
        // Seen from the far end, left and right swap over.
        let mut polygon = vec![start.right, end.left];
        if end.node {
            polygon.push(end.point);
        }
        polygon.extend([end.right, start.left]);
        if start.node {
            polygon.push(start.point);
        }
        // Cut after mitring, so that several walls may end on the same spot.
        for each in pair {
            for (face, normal) in faces(walls, wall, each) {
                polygon = clip(&polygon, |point| (point - face).dot(normal));
            }
        }
        result.insert(wall.id, polygon);
    }
    result
}
