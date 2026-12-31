// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Walls, with their openings, and slabs as solids made of triangles.

use glam::DVec2;
use maurer_core::model::{Opening, Project, Slab, Wall};

use crate::joints::{clip, outlines};

/// x, y, z, then the normal. Three vertices make a triangle.
pub type Vertex = [f64; 6];

/// The four plan corners of a wall, counter-clockwise.
pub(crate) fn footprint(wall: &Wall) -> [DVec2; 4] {
    let (start, end) = (DVec2::from(wall.start), DVec2::from(wall.end));
    let side = (end - start).normalize().perp() * wall.thickness / 2.0;
    [start - side, end - side, end + side, start + side]
}

fn area(polygon: &[DVec2]) -> f64 {
    let Some(&origin) = polygon.first() else {
        return 0.0;
    };
    let ring = (0..polygon.len()).map(|i| {
        let a = polygon[i] - origin;
        let b = polygon[(i + 1) % polygon.len()] - origin;
        a.perp_dot(b)
    });
    ring.sum::<f64>() / 2.0
}

fn turn(a: DVec2, b: DVec2, c: DVec2) -> f64 {
    (b - a).perp_dot(c - a)
}

fn close(a: DVec2, b: DVec2) -> bool {
    (a - b).abs().max_element() <= 1e-9
}

/// Split a polygon wherever a corner touches one of its edges from inside.
fn lobes(points: Vec<DVec2>) -> Vec<Vec<DVec2>> {
    let count = points.len();
    for i in 0..count {
        let mut ring = points.clone();
        ring.rotate_left(i);
        let here = ring[0];
        for k in 1..count.saturating_sub(1) {
            let (a, b) = (ring[k], ring[k + 1]);
            let between = (here - a).dot(here - b) < -1e-12;
            if between && turn(a, b, here).abs() < 1e-12 {
                let mut rest = vec![here];
                rest.extend_from_slice(&ring[k + 1..]);
                ring.truncate(k + 1);
                let mut found = lobes(ring);
                found.extend(lobes(rest));
                return found;
            }
        }
    }
    vec![points]
}

/// Cut a counter-clockwise polygon, convex or not, into triangles (ear clipping).
fn triangles(polygon: &[DVec2]) -> Vec<[DVec2; 3]> {
    let mut found = Vec::new();
    for mut left in lobes(polygon.to_vec()) {
        'ears: while left.len() >= 3 {
            let count = left.len();
            for i in 0..count {
                let (a, b, c) = (
                    left[(i + count - 1) % count],
                    left[i],
                    left[(i + 1) % count],
                );
                if turn(a, b, c).abs() < 1e-12 {
                    left.remove(i); // a straight or repeated corner
                    continue 'ears;
                }
                // A corner on the new edge blocks the ear as much as one inside it.
                let blocked = || {
                    left.iter()
                        .filter(|&&p| !close(p, a) && !close(p, b) && !close(p, c))
                        .any(|&p| turn(a, b, p).min(turn(b, c, p)).min(turn(c, a, p)) > -1e-12)
                };
                if turn(a, b, c) > 0.0 && !blocked() {
                    found.push([a, b, c]);
                    left.remove(i);
                    continue 'ears;
                }
            }
            break;
        }
    }
    found
}

fn vertex(point: DVec2, z: f64, normal: [f64; 3]) -> Vertex {
    [point.x, point.y, z, normal[0], normal[1], normal[2]]
}

/// Adds the solid with this plan outline to the mesh.
fn prism(mesh: &mut Vec<Vertex>, polygon: &[DVec2], bottom: f64, top: f64) {
    let (up, down) = ([0.0, 0.0, 1.0], [0.0, 0.0, -1.0]);
    for [a, b, c] in triangles(polygon) {
        mesh.extend([a, b, c].map(|p| vertex(p, top, up)));
        mesh.extend([a, c, b].map(|p| vertex(p, bottom, down)));
    }
    for (i, &a) in polygon.iter().enumerate() {
        let b = polygon[(i + 1) % polygon.len()];
        let size = (b - a).length();
        if size < 1e-9 {
            continue;
        }
        let out = [(b.y - a.y) / size, (a.x - b.x) / size, 0.0];
        mesh.extend([(a, bottom), (b, bottom), (b, top)].map(|(p, z)| vertex(p, z, out)));
        mesh.extend([(a, bottom), (b, top), (a, top)].map(|(p, z)| vertex(p, z, out)));
    }
}

/// The wall as pieces around its openings.
///
/// The openings must fit the wall and be ordered from its start. The outline is the
/// wall's plan shape after joining; without it the wall has square ends.
pub fn wall_mesh(
    wall: &Wall,
    elevation: f64,
    openings: &[&Opening],
    outline: Option<&[DVec2]>,
) -> Vec<Vertex> {
    let square = footprint(wall);
    // Cut and triangulate as if the wall started at the origin. Far from the origin,
    // rounding would otherwise upset the tolerances used here.
    let start = DVec2::from(wall.start);
    let outline: Vec<DVec2> = outline
        .unwrap_or(&square)
        .iter()
        .map(|&p| p - start)
        .collect();
    // (left, right, bottom, top); None reaches to the end of the outline.
    let mut pieces = Vec::new();
    let mut done = None;
    for o in openings {
        let (left, right) = (o.offset - o.width / 2.0, o.offset + o.width / 2.0);
        pieces.push((done, Some(left), 0.0, wall.height));
        pieces.push((Some(left), Some(right), 0.0, o.sill));
        pieces.push((Some(left), Some(right), o.sill + o.height, wall.height));
        done = Some(right);
    }
    pieces.push((done, None, 0.0, wall.height));

    let step = (DVec2::from(wall.end) - start) / wall.length();
    let mut mesh = Vec::new();
    for (left, right, bottom, top) in pieces {
        let mut polygon = outline.clone();
        if let Some(left) = left {
            polygon = clip(&polygon, |p| p.dot(step) - left);
        }
        if let Some(right) = right {
            polygon = clip(&polygon, |p| right - p.dot(step));
        }
        if area(&polygon) > 1e-9 && top - bottom > 1e-6 {
            prism(&mut mesh, &polygon, elevation + bottom, elevation + top);
        }
    }
    for vertex in &mut mesh {
        vertex[0] += start.x;
        vertex[1] += start.y;
    }
    mesh
}

pub fn slab_mesh(slab: &Slab, elevation: f64) -> Vec<Vertex> {
    let mut outline: Vec<DVec2> = slab.outline.iter().map(|&p| DVec2::from(p)).collect();
    if area(&outline) < 0.0 {
        outline.reverse(); // drawn clockwise
    }
    // Triangulated around its first corner, for the same reason as a wall.
    let origin = outline.first().copied().unwrap_or(DVec2::ZERO);
    for corner in &mut outline {
        *corner -= origin;
    }
    let mut mesh = Vec::new();
    prism(&mut mesh, &outline, elevation - slab.thickness, elevation);
    for vertex in &mut mesh {
        vertex[0] += origin.x;
        vertex[1] += origin.y;
    }
    mesh
}

/// Everything, or only the levels whose elevation is not above `top`.
pub fn project_mesh(project: &Project, top: Option<f64>) -> Vec<Vertex> {
    let elevation = |level_id| {
        project
            .levels
            .iter()
            .find(|level| level.id == level_id)
            .map(|level| level.elevation)
            .filter(|&at| top.is_none_or(|top| at <= top))
    };
    let shapes = outlines(project);
    let mut mesh = Vec::new();
    for wall in &project.walls {
        if let Some(at) = elevation(wall.level_id) {
            let shape = shapes.get(&wall.id).map(Vec::as_slice);
            mesh.extend(wall_mesh(wall, at, &project.openings_of(wall.id), shape));
        }
    }
    for slab in &project.slabs {
        if let Some(at) = elevation(slab.level_id) {
            mesh.extend(slab_mesh(slab, at));
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_cover_an_outline_that_touches_itself() {
        let outline =
            [(2.0, -0.3), (2.1, -0.3), (2.0, 0.0), (2.1, 0.3), (2.0, 0.3)].map(DVec2::from);
        let areas: Vec<f64> = triangles(&outline).iter().map(|t| area(t)).collect();
        assert!(areas.iter().all(|&a| a > 0.0));
        assert!((areas.iter().sum::<f64>() - 0.03).abs() < 1e-9);
    }
}
