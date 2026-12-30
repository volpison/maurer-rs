// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT

use maurer_core::model::Project;
use maurer_geom::{outlines, project_mesh};
use serde_json::json;

type Line = ((f64, f64), (f64, f64));

/// A project with one wall for each line, 3 m high, and these openings.
fn build(lines: &[Line], thickness: f64, openings: serde_json::Value) -> Project {
    let walls: Vec<_> = lines
        .iter()
        .enumerate()
        .map(|(i, (a, b))| {
            json!({"id": i + 2, "level_id": 1, "start": [a.0, a.1], "end": [b.0, b.1],
                   "thickness": thickness, "height": 3.0})
        })
        .collect();
    maurer_core::from_value(json!({
        "file_type": "maurer-project", "schema_version": 6, "min_reader_version": 2,
        "building": {"next_id": 100, "levels": [{"id": 1, "name": "G", "elevation": 0.0}],
                     "walls": walls, "openings": openings, "slabs": [], "room_names": [],
                     "site": null}
    }))
    .unwrap()
}

/// How many wall outlines hold the point (even-odd rule).
fn covering(project: &Project, x: f64, y: f64) -> usize {
    outlines(project)
        .values()
        .filter(|polygon| {
            let mut inside = false;
            for (i, a) in polygon.iter().enumerate() {
                let b = polygon[(i + 1) % polygon.len()];
                if (a.y > y) != (b.y > y) && x < a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y) {
                    inside = !inside;
                }
            }
            inside
        })
        .count()
}

fn volume(project: &Project) -> f64 {
    let six: f64 = project_mesh(project, None)
        .chunks(3)
        .map(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| glam::DVec3::from_slice(&t[i][..3]));
            a.dot(b.cross(c))
        })
        .sum();
    six / 6.0
}

const CORNER: &[Line] = &[((0.0, 0.0), (2.0, 0.0)), ((0.0, 0.0), (0.0, 2.0))];

#[test]
fn walls_never_overlap_where_they_meet() {
    const O: (f64, f64) = (0.0, 0.0);
    let through: Line = ((-2.0, 0.0), (2.0, 0.0));
    let cases: &[&[Line]] = &[
        CORNER,
        &[(O, (2.0, 0.0)), (O, (2.0, 1.5))],
        &[(O, (2.0, 0.0)), (O, (0.0, 2.0)), (O, (-2.0, 0.0))],
        &[(O, (2.0, 0.0)), (O, (1.5, 1.5)), (O, (-1.0, 2.0))],
        &[
            (O, (2.0, 0.0)),
            (O, (0.0, 2.0)),
            (O, (-2.0, 0.0)),
            (O, (0.0, -2.0)),
        ],
        &[through, ((0.0, 2.0), O)],
        &[through, ((-1.0, 1.0), O), ((1.0, 1.0), O)],
        &[through, ((0.0, 1.0), O), ((0.0, -1.0), O)],
    ];
    for (n, lines) in cases.iter().enumerate() {
        let project = build(lines, 0.2, json!([]));
        // A grid that avoids the centre lines, where edges lie.
        for i in 0..80 {
            for j in 0..80 {
                let (x, y) = (
                    -0.5 + (i as f64 + 0.37) / 80.0,
                    -0.5 + (j as f64 + 0.61) / 80.0,
                );
                assert!(covering(&project, x, y) <= 1, "case {n} at {x}, {y}");
            }
        }
    }
}

#[test]
fn outer_corner_is_filled() {
    assert_eq!(covering(&build(CORNER, 0.2, json!([])), -0.08, -0.05), 1);
}

#[test]
fn door_at_the_very_end_of_a_mitred_wall() {
    let door = json!([{"id": 9, "wall_id": 2, "kind": "door", "offset": 0.45,
                       "width": 0.9, "height": 2.1, "sill": 0.0}]);
    let whole = volume(&build(CORNER, 0.2, json!([])));
    // The mitre has already taken a 0.1 by 0.1 triangle out of the doorway.
    let taken = whole - volume(&build(CORNER, 0.2, door));
    assert!((taken - (0.9 * 0.2 - 0.005) * 2.1).abs() < 1e-9);
}

#[test]
fn short_and_thick_walls_keep_a_proper_shape() {
    let cases: &[(f64, &[Line])] = &[
        (0.6, &[((0.0, 0.0), (0.25, 0.0)), ((0.0, 0.0), (0.0, 2.0))]),
        (0.6, &[((-2.0, 0.0), (2.0, 0.0)), ((0.0, 0.25), (0.0, 0.0))]),
        (
            0.25,
            &[
                ((-1.0, 0.0), (1.0, 0.0)),
                ((-1.0, 0.25), (1.0, 0.25)),
                ((0.0, 0.0), (0.0, 0.25)),
            ],
        ),
    ];
    for &(thickness, lines) in cases {
        for polygon in outlines(&build(lines, thickness, json!([]))).values() {
            let twice: f64 = (0..polygon.len())
                .map(|i| polygon[i].perp_dot(polygon[(i + 1) % polygon.len()]))
                .sum();
            assert!(twice > 0.01);
        }
    }
}

#[test]
fn an_empty_project_has_no_mesh() {
    assert!(project_mesh(&build(&[], 0.2, json!([])), None).is_empty());
}

/// Where a building stands on the plan must not change its solid.
#[test]
fn far_from_the_origin_the_solid_is_the_same() {
    let door = json!([{"id": 9, "wall_id": 4, "kind": "door", "offset": 0.45,
                       "width": 0.9, "height": 2.1, "sill": 0.0}]);
    let at = |shift: f64| {
        let p = |x: f64, y: f64| (x + shift, y + shift);
        let mut project = build(
            &[
                (p(2.0, 2.0), p(2.0, 1.0)),
                (p(-1.0, 0.0), p(2.0, 1.0)),
                (p(2.0, 1.0), p(0.0, 0.0)),
            ],
            0.2,
            door.clone(),
        );
        project.walls[0].thickness = 0.6;
        project.walls[1].thickness = 0.3;
        // Measured back at the origin, so that the measuring itself stays exact.
        let six: f64 = project_mesh(&project, None)
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| {
                    glam::DVec3::from_slice(&t[i][..3]) - glam::DVec3::new(shift, shift, 0.0)
                });
                a.dot(b.cross(c))
            })
            .sum();
        six / 6.0
    };
    let near = at(0.0);
    for shift in [1e5, 1e6] {
        assert!(
            (at(shift) - near).abs() < 1e-6,
            "{shift}: {} is not {near}",
            at(shift)
        );
    }
}
