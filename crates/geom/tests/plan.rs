// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The plan: what each level shows, and that it matches the Python program.

use std::path::PathBuf;

use maurer_core::model::{Point, Project};
use maurer_geom::{Detail, PlanView, north_arrow, plan};

/// Made by scripts/python_plan_figures.py.
const FIGURES: &str = include_str!("python_plan_figures.txt");

fn sample(name: &str) -> Project {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    maurer_core::load(root.join(name)).unwrap()
}

/// The lines of the figures whose name starts with this: the rest of the name, and the numbers.
fn figures(kind: &str) -> Vec<(&'static str, Vec<f64>)> {
    let found: Vec<_> = FIGURES
        .lines()
        .filter_map(|line| {
            let (name, numbers) = line.split_once(' ')?;
            let rest = name.strip_prefix(kind)?;
            let numbers = numbers.split_whitespace();
            Some((rest, numbers.map(|n| n.parse().unwrap()).collect()))
        })
        .collect();
    assert!(!found.is_empty(), "no figures for {kind}");
    found
}

fn matches(found: &[f64], wanted: &[f64], name: &str) {
    assert_eq!(found.len(), wanted.len(), "{name}: {found:?}");
    for (found, wanted) in found.iter().zip(wanted) {
        assert!(
            (found - wanted).abs() < 1e-5,
            "{name}: {found} is not {wanted}"
        );
    }
}

#[test]
fn door_and_window_symbols_match_the_python_program() {
    for (name, wanted) in figures("symbol:") {
        let (file, id) = name.split_once(':').unwrap();
        let project = sample(file);
        let symbol = project
            .levels
            .iter()
            .flat_map(|level| plan(&project, level.id).openings)
            .find(|symbol| symbol.opening_id == id.parse::<i64>().unwrap())
            .unwrap();
        let mut points: Vec<Point> = symbol.frame.to_vec();
        match symbol.detail {
            Detail::Window { glass } => points.extend(glass),
            Detail::Door { leaf, swing } => points.extend(leaf.into_iter().chain(swing)),
        }
        matches(points.as_flattened(), &wanted, name);
    }
}

#[test]
fn zoom_and_grid_match_the_python_program() {
    let mut view = PlanView::new(800.0, 600.0);
    let (xs, ys) = (figures("grid-x:"), figures("grid-y:"));
    for (i, (name, wanted)) in figures("zoom:").into_iter().enumerate() {
        let [x, y, wheel, after @ ..] = &wanted[..] else {
            panic!("zoom:{name}");
        };
        view.zoom([*x, *y], *wheel);
        matches(&[view.scale, view.origin[0], view.origin[1]], after, name);
        let grid = view.grid(800.0, 600.0);
        matches(&grid.xs, &xs[i].1, name);
        matches(&grid.ys, &ys[i].1, name);
    }
}

#[test]
fn north_arrow_matches_the_python_program() {
    for (north, wanted) in figures("north:") {
        let found = north_arrow(800.0, north.parse().unwrap());
        let mut points = vec![found.letter];
        points.extend(found.arrow);
        matches(points.as_flattened(), &wanted, north);
    }
}

#[test]
fn a_level_shows_its_own_things_and_the_walls_below() {
    let project = sample("samples/house.maurer");
    let (ground, upper) = (plan(&project, 1), plan(&project, 2));
    let walls_on = |level| {
        project
            .walls
            .iter()
            .filter(|wall| wall.level_id == level)
            .count()
    };
    assert_eq!(ground.walls.len(), walls_on(1));
    assert!(ground.below.is_empty());
    assert_eq!(upper.walls.len(), walls_on(2));
    assert_eq!(upper.below, ground.walls);
    assert_eq!(
        ground.openings.len() + upper.openings.len(),
        project.openings.len()
    );
    assert_eq!(ground.slabs.len() + upper.slabs.len(), project.slabs.len());
}

#[test]
fn an_unknown_level_is_empty() {
    assert_eq!(
        plan(&sample("samples/house.maurer"), -1),
        Default::default()
    );
}

#[test]
fn screen_and_plan_positions_go_both_ways() {
    let mut view = PlanView::new(800.0, 600.0);
    view.pan([13.0, -7.0]);
    let there = view.to_screen([2.5, 4.0]);
    assert_eq!(there, [160.0 + 13.0 + 125.0, 480.0 - 7.0 - 200.0]);
    matches(&view.to_plan(there), &[2.5, 4.0], "back");
}

#[test]
fn minus_zero_is_the_same_elevation_as_zero() {
    let mut project = sample("samples/house.maurer");
    (project.levels[0].elevation, project.levels[1].elevation) = (0.0, -0.0);
    // Equal elevations are ordered by ID, so level 1 is still the lower one.
    assert!(plan(&project, 1).below.is_empty());
    assert_eq!(plan(&project, 2).below, plan(&project, 1).walls);
}

/// The smallest and largest screen position of the walls.
fn extent(view: &PlanView, project: &Project) -> (Point, Point) {
    let ends = project.walls.iter().flat_map(|w| [w.start, w.end]);
    ends.map(|p| view.to_screen(p)).fold(
        ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
        |(low, high), [x, y]| {
            (
                [low[0].min(x), low[1].min(y)],
                [high[0].max(x), high[1].max(y)],
            )
        },
    )
}

#[test]
fn a_project_opens_centred_wherever_it_was_drawn() {
    let mut project = sample("samples/house.maurer");
    for wall in &mut project.walls {
        for end in [&mut wall.start, &mut wall.end] {
            *end = [end[0] + 500.0, end[1] - 300.0];
        }
    }
    project.slabs.clear();
    let view = PlanView::centred(&project, 800.0, 600.0);
    assert_eq!(view.scale, 50.0);
    let (low, high) = extent(&view, &project);
    matches(
        &[(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0],
        &[400.0, 300.0],
        "centre",
    );
}

#[test]
fn a_building_too_large_for_the_pane_is_zoomed_out_to_fit() {
    let project = sample("samples/house.maurer");
    let view = PlanView::centred(&project, 280.0, 600.0);
    let (low, high) = extent(&view, &project);
    assert!(view.scale < 50.0);
    assert!(low[0] >= 39.0 && high[0] <= 241.0, "{low:?} {high:?}");
}

#[test]
fn an_empty_project_keeps_the_usual_start() {
    let mut project = sample("samples/house.maurer");
    project.walls.clear();
    project.slabs.clear();
    let view = PlanView::centred(&project, 800.0, 600.0);
    assert_eq!(view, PlanView::new(800.0, 600.0));
}

#[test]
fn a_very_large_building_fits_and_the_wheel_can_return_to_it() {
    let mut project = sample("samples/house.maurer");
    project.walls[0].end = [1000.0, 0.0];
    let mut view = PlanView::centred(&project, 300.0, 600.0);
    let (low, high) = extent(&view, &project);
    assert!(low[0] >= 39.0 && high[0] <= 261.0, "{low:?} {high:?}");
    let fitted = view.scale;
    assert!(view.grid(300.0, 600.0).xs.len() <= 16);
    view.zoom([150.0, 300.0], 3000.0);
    view.zoom([150.0, 300.0], -9000.0);
    assert_eq!(view.scale, fitted);
}
