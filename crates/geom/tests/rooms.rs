// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! Rooms: the cases of the Python program's tests, and its results on many layouts.

use std::path::PathBuf;

use glam::DVec2;
use maurer_core::model::{Extra, Wall};
use maurer_geom::{Room, find_rooms, plan};

/// Made by scripts/python_plan_figures.py.
const FIGURES: &str = include_str!("python_plan_figures.txt");

type Line = ((f64, f64), (f64, f64), f64);

fn wall((start, end, thickness): Line) -> Wall {
    Wall {
        id: 0,
        level_id: 1,
        start: start.into(),
        end: end.into(),
        thickness,
        height: 2.8,
        extra: Extra::default(),
    }
}

fn build(lines: &[Line]) -> Vec<Room> {
    let walls: Vec<Wall> = lines.iter().copied().map(wall).collect();
    find_rooms(&walls.iter().collect::<Vec<_>>())
}

/// Walls 0.2 m thick from each corner to the next, and back to the first.
fn ring(corners: &[(f64, f64)]) -> Vec<Line> {
    let next = corners.iter().cycle().skip(1);
    corners
        .iter()
        .zip(next)
        .map(|(&a, &b)| (a, b, 0.2))
        .collect()
}

fn square(x: f64, y: f64, size: f64) -> Vec<Line> {
    ring(&[(x, y), (x + size, y), (x + size, y + size), (x, y + size)])
}

fn boxed() -> Vec<Line> {
    ring(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)])
}

fn boxed_with(more: &[Line]) -> Vec<Room> {
    build(&[boxed(), more.to_vec()].concat())
}

fn close(found: f64, wanted: f64) {
    assert!((found - wanted).abs() < 1e-5, "{found} is not {wanted}");
}

fn areas(found: &[Room], mut wanted: Vec<f64>) {
    let mut found: Vec<f64> = found.iter().map(|room| room.area).collect();
    assert_eq!(found.len(), wanted.len(), "{found:?}");
    found.sort_by(f64::total_cmp);
    wanted.sort_by(f64::total_cmp);
    found.into_iter().zip(wanted).for_each(|(a, b)| close(a, b));
}

fn largest(rooms: &[Room]) -> &Room {
    rooms
        .iter()
        .max_by(|a, b| a.area.total_cmp(&b.area))
        .unwrap()
}

#[test]
fn measured_to_the_wall_faces() {
    let found = build(&boxed());
    areas(&found, vec![3.8 * 2.8]);
    close(found[0].perimeter, 2.0 * (3.8 + 2.8));
}

#[test]
fn walls_thicker_than_the_room_leave_no_room() {
    let with = |size: f64, thickness| {
        let lines: Vec<Line> = square(0.0, 0.0, size)
            .into_iter()
            .map(|(a, b, _)| (a, b, thickness))
            .collect();
        build(&lines)
    };
    assert_eq!(with(0.5, 0.6), []);
    assert_eq!(with(0.5, 1.0), []);
    assert_eq!(with(0.2, 1.0), []);
    areas(&with(0.5, 0.1), vec![0.4 * 0.4]);
}

#[test]
fn a_box_of_text_must_be_all_floor() {
    let narrow = build(&ring(&[(0.0, 0.0), (4.0, 0.0), (4.0, 0.4), (0.0, 0.4)]));
    assert!(narrow[0].fits(1.0, 0.15));
    assert!(!narrow[0].fits(1.0, 0.3));
    assert!(!narrow[0].fits(4.0, 0.15));
}

#[test]
fn a_box_of_text_must_not_cover_a_small_inner_enclosure() {
    let outer = ring(&[(0.0, 0.0), (12.0, 0.0), (12.0, 6.0), (0.0, 6.0)]);
    let column = ring(&[(5.8, 3.6), (6.2, 3.6), (6.2, 3.9), (5.8, 3.9)]);
    let found = build(&[outer, column].concat());
    let room = largest(&found);
    assert!(room.fits(1.0, 0.2));
    assert!(!room.fits(10.0, 2.0 * (3.75 - room.label.y).abs() * 1.5));
}

#[test]
fn a_wall_too_short_to_measure_is_ignored() {
    let found = boxed_with(&[((2.0, 0.0), (2.0, 1e-200), 0.2)]);
    areas(&found, vec![3.8 * 2.8]);
}

#[test]
fn drawing_direction_does_not_matter() {
    let back: Vec<Line> = boxed()
        .into_iter()
        .rev()
        .map(|(a, b, t)| (b, a, t))
        .collect();
    areas(&build(&back), vec![3.8 * 2.8]);
}

#[test]
fn open_walls_make_no_room() {
    assert_eq!(build(&boxed()[..3]), []);
    assert_eq!(build(&[]), []);
}

#[test]
fn partitions_stubs_and_crossings() {
    let partition = boxed_with(&[((1.0, 0.0), (1.0, 3.0), 0.2)]);
    areas(&partition, vec![0.8 * 2.8, 2.8 * 2.8]);
    let stub = boxed_with(&[((2.0, 0.0), (2.0, 1.0), 0.2)]);
    areas(&stub, vec![3.8 * 2.8]);
    let crossed = boxed_with(&[
        ((2.0, -1.0), (2.0, 4.0), 0.2),
        ((-1.0, 1.5), (5.0, 1.5), 0.2),
    ]);
    areas(&crossed, vec![1.8 * 1.3; 4]);
}

#[test]
fn an_l_shape_has_its_label_inside() {
    let found = build(&ring(&[
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 1.0),
        (1.0, 1.0),
        (1.0, 6.0),
        (0.0, 6.0),
    ]));
    areas(&found, vec![5.8 * 0.8 + 0.8 * 5.0]);
    let label = found[0].label;
    assert!(label.x < 0.9 || label.y < 0.9, "{label}");
}

#[test]
fn thickness_that_changes_along_a_side() {
    let mut lines = vec![((0.0, 0.0), (2.0, 0.0), 0.2), ((2.0, 0.0), (4.0, 0.0), 0.4)];
    lines.extend(boxed().into_iter().skip(1));
    areas(&build(&lines), vec![3.8 * 2.8 - 0.1 * 1.9]);
}

#[test]
fn free_standing_walls_inside_are_taken_out() {
    let found = boxed_with(&square(1.0, 1.0, 1.0));
    areas(&found, vec![0.8 * 0.8, 3.8 * 2.8 - 1.2 * 1.2]);
    let big = largest(&found);
    assert_eq!(big.holes.len(), 1);
    assert!(!big.contains(DVec2::new(1.5, 1.5)));
    let label = big.label;
    assert!(!(0.9 < label.x && label.x < 2.1 && 0.9 < label.y && label.y < 2.1));
    // A wall that joins the inner room to the outer one closes nothing off.
    let mut joined = square(1.0, 1.0, 1.0);
    joined.push(((0.0, 1.0), (1.0, 1.0), 0.2));
    areas(&boxed_with(&joined), vec![0.8 * 0.8, 3.8 * 2.8 - 1.2 * 1.2]);
}

#[test]
fn walls_drawn_twice_count_once() {
    let again = [((0.0, 0.0), (4.0, 0.0), 0.2), ((1.0, 0.0), (3.0, 0.0), 0.2)];
    areas(&boxed_with(&again), vec![3.8 * 2.8]);
}

#[test]
fn far_from_the_origin() {
    let far: Vec<Line> = boxed()
        .into_iter()
        .map(|(a, b, t)| ((a.0 + 1e5, a.1 + 1e5), (b.0 + 1e5, b.1 + 1e5), t))
        .collect();
    areas(&build(&far), vec![3.8 * 2.8]);
}

/// The numbers of the line of the figures with this name.
fn figures(name: &str) -> Vec<f64> {
    let line = FIGURES
        .lines()
        .find_map(|line| line.strip_prefix(name)?.strip_prefix(' '))
        .unwrap_or_else(|| panic!("no figures for {name}"));
    line.split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect()
}

fn matches_python<'a>(rooms: impl Iterator<Item = &'a Room>, name: &str) {
    let mut rows: Vec<[f64; 5]> = rooms
        .map(|r| {
            let holes = r.holes.len() as f64;
            [r.label.x, r.label.y, r.area, r.perimeter, holes]
        })
        .collect();
    rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let wanted = figures(name);
    let found: Vec<f64> = rows.into_iter().flatten().collect();
    assert_eq!(found.len(), wanted.len(), "{name}: {found:?}");
    for (a, b) in found.iter().zip(&wanted) {
        assert!((a - b).abs() < 1e-5, "{name}: {found:?} {wanted:?}");
    }
}

#[test]
fn many_random_layouts_match_the_python_program() {
    for seed in 0..120 {
        let lines: Vec<Line> = figures(&format!("walls:{seed}"))
            .as_chunks::<5>()
            .0
            .iter()
            .map(|w| ((w[0], w[1]), (w[2], w[3]), w[4]))
            .collect();
        matches_python(build(&lines).iter(), &format!("random:{seed}"));
    }
}

#[test]
fn the_samples_match_the_python_program_and_keep_their_names() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in ["samples/house.maurer", "samples/joints.maurer"] {
        let project = maurer_core::load(root.join(file)).unwrap();
        for level in &project.levels {
            let rooms = plan(&project, level.id).rooms;
            matches_python(
                rooms.iter().map(|named| &named.room),
                &format!("rooms:{file}:{}", level.id),
            );
        }
    }
    let house = maurer_core::load(root.join("samples/house.maurer")).unwrap();
    let mut names: Vec<_> = plan(&house, 1)
        .rooms
        .into_iter()
        .filter_map(|r| r.name)
        .collect();
    names.sort();
    assert_eq!(names, ["Kitchen", "Living room"]);
}
