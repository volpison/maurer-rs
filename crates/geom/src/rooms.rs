// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Rooms: the spaces that the walls of one level close off.
//!
//! Worked out from the walls each time and never saved. The centre lines form a
//! network; each closed face of it is a room, measured to the faces of its walls.
//! This follows `core/rooms.py` of the Python program step by step.

use std::collections::{HashMap, HashSet};

use glam::DVec2;
use maurer_core::model::{Project, RoomName, Wall};

/// Metres: points this close are the same point.
const TOLERANCE: f64 = 1e-4;
/// Square metres: smaller gaps between walls are not rooms.
const MIN_AREA: f64 = 0.1;

#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    /// The inside faces of the surrounding walls, anticlockwise.
    pub outline: Vec<DVec2>,
    /// Outlines of free-standing walls inside the room.
    pub holes: Vec<Vec<DVec2>>,
    pub area: f64,
    pub perimeter: f64,
    /// A point inside the room, to write its area at.
    pub label: DVec2,
}

impl Room {
    fn rings(&self) -> impl Iterator<Item = &[DVec2]> {
        std::iter::once(&self.outline)
            .chain(&self.holes)
            .map(Vec::as_slice)
    }

    /// Whether the point is on the floor of the room.
    pub fn contains(&self, point: DVec2) -> bool {
        inside(point, self.rings())
    }

    /// Whether a box of this size, centred on the label, is all floor.
    pub fn fits(&self, width: f64, height: f64) -> bool {
        let half = DVec2::new(width, height) / 2.0;
        let (low, high) = (self.label - half, self.label + half);
        // The label is on the floor, so the box is too unless a wall face runs through it.
        !self
            .rings()
            .any(|ring| sides(ring).any(|(a, b)| enters(a, b, low, high)))
    }
}

/// The names pinned in this room, oldest first. The first one is shown.
pub fn names_in<'a>(project: &'a Project, level_id: i64, room: &Room) -> Vec<&'a RoomName> {
    let mut found: Vec<_> = project
        .room_names
        .iter()
        .filter(|name| name.level_id == level_id && room.contains(name.at.into()))
        .collect();
    found.sort_by_key(|name| name.id);
    found
}

/// One closed walk around the network.
struct Face {
    /// Which connected group of walls it belongs to.
    part: usize,
    halves: Vec<f64>,
    centre: Vec<DVec2>,
    inner: Vec<DVec2>,
}

/// The rooms closed by these walls, which must all be on the same level.
pub fn find_rooms(walls: &[&Wall]) -> Vec<Room> {
    let (points, mut edges) = network(walls);
    let mut found = cycles(&points, &edges);
    // A wall with the same face on both sides closes nothing off.
    let mut bridges = HashSet::new();
    for cycle in &found {
        let steps: HashSet<_> = steps(cycle).collect();
        let both = steps.iter().filter(|&&(a, b)| steps.contains(&(b, a)));
        bridges.extend(both.map(|&(a, b)| key(a, b)));
    }
    if !bridges.is_empty() {
        edges.retain(|(pair, _)| !bridges.contains(pair));
        found = cycles(&points, &edges);
    }
    let part = parts(&edges);
    let thickness: HashMap<_, _> = edges.iter().copied().collect();

    let (mut faces, mut outsides) = (Vec::new(), Vec::new());
    for cycle in found {
        let centre: Vec<_> = cycle.iter().map(|&node| points[node]).collect();
        let halves: Vec<_> = steps(&cycle)
            .map(|(a, b)| thickness[&key(a, b)] / 2.0)
            .collect();
        let face = Face {
            part: part[&cycle[0]],
            inner: inset(&centre, &halves),
            halves,
            centre,
        };
        if area(&face.centre) > 0.0 {
            faces.push(face);
        } else {
            outsides.push(face);
        }
    }

    let mut holes = vec![Vec::new(); faces.len()];
    for outside in outsides {
        // The smallest face of another group of walls that is around this one.
        let around = faces
            .iter()
            .enumerate()
            .filter(|(_, face)| {
                face.part != outside.part
                    && inside(outside.centre[0], std::iter::once(&face.centre[..]))
            })
            .map(|(i, face)| (area(&face.centre), i))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        if let Some((_, i)) = around {
            holes[i].push(outside.inner);
        }
    }

    let mut rooms = Vec::new();
    for (face, within) in faces.into_iter().zip(holes) {
        // Holes are clockwise, so their areas are negative.
        let floor = area(&face.inner) + within.iter().map(|hole| area(hole)).sum::<f64>();
        if floor < MIN_AREA || !keeps_direction(&face) || !clear(&face) {
            continue;
        }
        let rings: Vec<&[DVec2]> = std::iter::once(&face.inner)
            .chain(&within)
            .map(Vec::as_slice)
            .collect();
        let perimeter = rings
            .iter()
            .flat_map(|ring| sides(ring))
            .map(|(a, b)| a.distance(b))
            .sum();
        let label = label(&rings);
        rooms.push(Room {
            outline: face.inner,
            holes: within,
            area: floor,
            perimeter,
            label,
        });
    }
    rooms
}

/// The sides of a ring, the last one back to the start.
fn sides(ring: &[DVec2]) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
    (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()]))
}

fn steps(cycle: &[usize]) -> impl Iterator<Item = (usize, usize)> + '_ {
    (0..cycle.len()).map(|i| (cycle[i], cycle[(i + 1) % cycle.len()]))
}

/// The same for both directions of a stretch of wall.
fn key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

/// Stretches of wall between two points, in the order found, with their thickness.
type Edges = Vec<((usize, usize), f64)>;

fn network(walls: &[&Wall]) -> (Vec<DVec2>, Edges) {
    let mut points: Vec<DVec2> = Vec::new();
    let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut node = |point: DVec2| {
        let cell = |v: f64| (v / TOLERANCE).floor() as i64;
        let (x, y) = (cell(point.x), cell(point.y));
        for i in [x.saturating_sub(1), x, x.saturating_add(1)] {
            for j in [y.saturating_sub(1), y, y.saturating_add(1)] {
                for &found in cells.get(&(i, j)).into_iter().flatten() {
                    if points[found].distance(point) <= TOLERANCE {
                        return found;
                    }
                }
            }
        }
        points.push(point);
        cells.entry((x, y)).or_default().push(points.len() - 1);
        points.len() - 1
    };

    // Where each wall is cut: how far along it, and the point.
    let ends = |wall: &Wall| (DVec2::from(wall.start), DVec2::from(wall.end));
    let mut cuts: Vec<Vec<(f64, DVec2)>> = walls
        .iter()
        .map(|wall| {
            let (start, end) = ends(wall);
            vec![(0.0, start), (1.0, end)]
        })
        .collect();
    let boxes: Vec<(DVec2, DVec2)> = walls
        .iter()
        .map(|wall| {
            let (start, end) = ends(wall);
            (start.min(end) - TOLERANCE, start.max(end) + TOLERANCE)
        })
        .collect();
    for (i, &first) in walls.iter().enumerate() {
        for (j, &second) in walls.iter().enumerate().skip(i + 1) {
            let (a, b) = (boxes[i], boxes[j]);
            if a.0.x > b.1.x || b.0.x > a.1.x || a.0.y > b.1.y || b.0.y > a.1.y {
                continue;
            }
            for (wall, other, at) in [(first, second, i), (second, first, j)] {
                for end in [other.start, other.end] {
                    if let Some(share) = along(end.into(), wall) {
                        cuts[at].push((share, end.into()));
                    }
                }
            }
            if let Some((t, u, point)) = crossing(first, second) {
                cuts[i].push((t, point));
                cuts[j].push((u, point));
            }
        }
    }

    let mut edges: Edges = Vec::new();
    let mut places: HashMap<(usize, usize), usize> = HashMap::new();
    for (wall, mut found) in walls.iter().zip(cuts) {
        found.sort_by(|a, b| {
            (a.0.total_cmp(&b.0))
                .then(a.1.x.total_cmp(&b.1.x))
                .then(a.1.y.total_cmp(&b.1.y))
        });
        let chain: Vec<usize> = found.into_iter().map(|(_, point)| node(point)).collect();
        for pair in chain.windows(2) {
            if pair[0] == pair[1] {
                continue;
            }
            let pair = key(pair[0], pair[1]);
            let place = *places.entry(pair).or_insert_with(|| {
                edges.push((pair, 0.0));
                edges.len() - 1
            });
            edges[place].1 = edges[place].1.max(wall.thickness);
        }
    }
    (points, edges)
}

/// How far along the wall (0 to 1) the point lies, or None when it is not on it.
fn along(point: DVec2, wall: &Wall) -> Option<f64> {
    let start = DVec2::from(wall.start);
    let step = DVec2::from(wall.end) - start;
    let long = step.length_squared();
    if long < TOLERANCE * TOLERANCE {
        return None; // only a hand-edited file has walls this short
    }
    let share = (point - start).dot(step) / long;
    let on = share > 0.0 && share < 1.0 && point.distance(start + step * share) <= TOLERANCE;
    on.then_some(share)
}

/// Where two walls cross: the share of each, and the point.
fn crossing(first: &Wall, second: &Wall) -> Option<(f64, f64, DVec2)> {
    let (a, c) = (DVec2::from(first.start), DVec2::from(second.start));
    let (d, e) = (DVec2::from(first.end) - a, DVec2::from(second.end) - c);
    let turn = d.perp_dot(e);
    if turn.abs() < 1e-9 {
        return None;
    }
    let t = (c - a).perp_dot(e) / turn;
    let u = (c - a).perp_dot(d) / turn;
    (t > 0.0 && t < 1.0 && u > 0.0 && u < 1.0).then(|| (t, u, a + d * t))
}

/// Walk every face, keeping it on the left.
fn cycles(points: &[DVec2], edges: &Edges) -> Vec<Vec<usize>> {
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); points.len()];
    let mut order = Vec::new(); // points as they first appear, to walk from
    for &((a, b), _) in edges {
        for (from, to) in [(a, b), (b, a)] {
            if near[from].is_empty() {
                order.push(from);
            }
            near[from].push(to);
        }
    }
    for &node in &order {
        near[node].sort_by(|&a, &b| {
            let angle = |other: usize| (points[other] - points[node]).to_angle();
            angle(a).total_cmp(&angle(b))
        });
    }
    let (mut cycles, mut walked) = (Vec::new(), HashSet::new());
    for &first in &order {
        for &second in &near[first] {
            let (mut cycle, mut step) = (Vec::new(), (first, second));
            while walked.insert(step) {
                cycle.push(step.0);
                let (here, there) = step;
                let turns = &near[there];
                let back = turns.iter().position(|&n| n == here).unwrap_or(0);
                step = (there, turns[(back + turns.len() - 1) % turns.len()]);
            }
            if !cycle.is_empty() {
                cycles.push(cycle);
            }
        }
    }
    cycles
}

/// For each point, a number shared by all points joined to it.
fn parts(edges: &Edges) -> HashMap<usize, usize> {
    fn root(parent: &mut HashMap<usize, usize>, mut node: usize) -> usize {
        loop {
            let up = *parent.entry(node).or_insert(node);
            if up == node {
                return node;
            }
            let above = *parent.entry(up).or_insert(up);
            parent.insert(node, above);
            node = above;
        }
    }
    let mut parent = HashMap::new();
    for &((a, b), _) in edges {
        let (a, b) = (root(&mut parent, a), root(&mut parent, b));
        parent.insert(a, b);
    }
    let nodes: Vec<_> = parent.keys().copied().collect();
    nodes
        .into_iter()
        .map(|node| (node, root(&mut parent, node)))
        .collect()
}

/// Move each side of the ring to its left by half its wall's thickness.
fn inset(ring: &[DVec2], halves: &[f64]) -> Vec<DVec2> {
    let lines: Vec<(DVec2, DVec2, DVec2)> = sides(ring)
        .zip(halves)
        .map(|((a, b), &half)| {
            let step = (b - a) / a.distance(b);
            let aside = step.perp() * half;
            (a + aside, b + aside, step)
        })
        .collect();
    let mut corners = Vec::new();
    for (i, &(q, _, e)) in lines.iter().enumerate() {
        let (p, end, d) = lines[(i + lines.len() - 1) % lines.len()];
        let turn = d.perp_dot(e);
        if turn.abs() < 1e-6 {
            // In line: a step where the thickness changes.
            corners.push(end);
            if end.distance(q) > TOLERANCE {
                corners.push(q);
            }
        } else {
            corners.push(p + d * ((q - p).perp_dot(e) / turn));
        }
    }
    corners
}

/// False when the walls are so thick that the inside has turned itself inside out.
fn keeps_direction(face: &Face) -> bool {
    let spread = |ring: &[DVec2]| {
        let low = ring.iter().copied().fold(DVec2::INFINITY, DVec2::min);
        let high = ring.iter().copied().fold(DVec2::NEG_INFINITY, DVec2::max);
        high - low
    };
    let (small, big) = (spread(&face.inner), spread(&face.centre));
    small.x <= big.x + TOLERANCE
        && small.y <= big.y + TOLERANCE
        && inside(
            label(&[&face.inner]),
            std::iter::once(face.centre.as_slice()),
        )
}

/// False when a spot meant to be floor is inside a wall: opposite walls have overlapped.
fn clear(face: &Face) -> bool {
    let point = label(&[&face.inner]);
    sides(&face.centre)
        .zip(&face.halves)
        .all(|((a, b), &half)| {
            let step = b - a;
            let length = step.length();
            let along = (point - a).dot(step) / length;
            let aside = step.perp_dot(point - a).abs() / length;
            !(0.0 <= along && along <= length && aside < half - TOLERANCE)
        })
}

/// Whether the segment from a to b passes through the inside of the box.
fn enters(a: DVec2, b: DVec2, low: DVec2, high: DVec2) -> bool {
    let (mut first, mut last) = (0.0_f64, 1.0_f64); // the part still inside, as shares
    for axis in 0..2 {
        let step = b[axis] - a[axis];
        if step == 0.0 {
            if !(low[axis] < a[axis] && a[axis] < high[axis]) {
                return false;
            }
            continue;
        }
        let (one, other) = ((low[axis] - a[axis]) / step, (high[axis] - a[axis]) / step);
        first = first.max(one.min(other));
        last = last.min(one.max(other));
    }
    first < last
}

/// Positive when anticlockwise.
fn area(ring: &[DVec2]) -> f64 {
    let from = ring[0]; // measured from a corner, to stay exact far from the origin
    sides(ring)
        .map(|(a, b)| (a - from).perp_dot(b - from))
        .sum::<f64>()
        / 2.0
}

/// Where the line at height y crosses the rings, from left to right.
fn crossings<'a>(y: f64, rings: impl Iterator<Item = &'a [DVec2]>) -> Vec<f64> {
    let mut found: Vec<f64> = rings
        .flat_map(sides)
        .filter(|(a, b)| (a.y > y) != (b.y > y))
        .map(|(a, b)| a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y))
        .collect();
    found.sort_by(f64::total_cmp);
    found
}

fn inside<'a>(point: DVec2, rings: impl Iterator<Item = &'a [DVec2]>) -> bool {
    let beyond = crossings(point.y, rings)
        .into_iter()
        .filter(|&x| x > point.x);
    beyond.count() % 2 == 1
}

/// The middle of the widest stretch of floor on a few lines across the room.
fn label(rings: &[&[DVec2]]) -> DVec2 {
    let ys = rings[0].iter().map(|p| p.y);
    let low = ys.clone().fold(f64::INFINITY, f64::min);
    let high = ys.fold(f64::NEG_INFINITY, f64::max);
    let (mut widest, mut best) = (-1.0, rings[0][0]);
    for share in [0.5, 0.3, 0.7, 0.15, 0.85] {
        let y = low + (high - low) * share;
        for pair in crossings(y, rings.iter().copied()).as_chunks::<2>().0 {
            if pair[1] - pair[0] > widest + TOLERANCE {
                widest = pair[1] - pair[0];
                best = DVec2::new((pair[0] + pair[1]) / 2.0, y);
            }
        }
    }
    best
}
