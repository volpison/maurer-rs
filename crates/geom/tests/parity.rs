// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! The meshes and the camera must match the Python program.

use std::path::PathBuf;

use glam::{DVec3, DVec4};
use maurer_geom::{framing_distance, project_mesh, view_projection};

/// Made by scripts/python_figures.py.
const FIGURES: &str = include_str!("python_figures.txt");

#[test]
fn meshes_match_the_python_program() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut checked = 0;
    for line in FIGURES.lines().filter(|line| !line.starts_with('#')) {
        let mut parts = line.split_whitespace();
        let name = parts.next().unwrap();
        let wanted: Vec<f64> = parts.map(|part| part.parse().unwrap()).collect();
        let mesh = project_mesh(&maurer_core::load(root.join(name)).unwrap(), None);

        let (mut area, mut volume) = (0.0, 0.0);
        let mut low = DVec3::splat(f64::INFINITY);
        let mut high = DVec3::splat(f64::NEG_INFINITY);
        for triangle in mesh.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| DVec3::from_slice(&triangle[i][..3]));
            area += (b - a).cross(c - a).length() / 2.0;
            volume += a.dot(b.cross(c)) / 6.0;
            low = low.min(a).min(b).min(c);
            high = high.max(a).max(b).max(c);
        }
        let found = [
            (mesh.len() / 3) as f64,
            area,
            volume,
            low.x,
            low.y,
            low.z,
            high.x,
            high.y,
            high.z,
        ];
        assert_eq!(found.len(), wanted.len(), "{name}");
        assert_eq!(found[0], wanted[0], "{name}: triangles");
        for (found, wanted) in found.iter().zip(&wanted) {
            assert!(
                (found - wanted).abs() < 1e-5,
                "{name}: {found} is not {wanted}"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 4);
}

#[test]
fn camera_matches_the_python_program() {
    let matrix = view_projection(DVec3::new(2.0, 3.0, 1.0), 0.7, 0.5, 10.0, 1.5);
    let rows = [
        [
            -1.0368527184332414,
            1.2309949210782098,
            0.0,
            -1.619279326368146,
        ],
        [
            -0.8852556045854387,
            -0.7456405094821333,
            2.118671723017864,
            1.8887610145994123,
        ],
        [
            -0.672555934259376,
            -0.5664860486381631,
            -0.4803853494922995,
            13.344775183745362,
        ],
        [
            -0.6712121661589577,
            -0.5653542083811438,
            -0.479425538604203,
            13.517912496065552,
        ],
    ];
    for (i, row) in rows.into_iter().enumerate() {
        assert!(
            (matrix.row(i) - DVec4::from(row)).abs().max_element() < 1e-9,
            "row {i}"
        );
    }
    assert!((framing_distance(5.0, 0.5) - 27.11991301782307).abs() < 1e-9);
}

#[test]
fn target_is_at_the_centre_of_the_screen() {
    let matrix = view_projection(DVec3::new(2.0, 3.0, 1.0), 0.7, 0.5, 10.0, 1.5);
    let seen = matrix * DVec4::new(2.0, 3.0, 1.0, 1.0);
    assert!((seen.x / seen.w).abs() < 1e-9 && (seen.y / seen.w).abs() < 1e-9);
}

#[test]
fn framing_fits_a_narrow_view() {
    for aspect in [0.5, 1.0, 2.0] {
        let distance = framing_distance(5.0, aspect);
        let matrix = view_projection(DVec3::ZERO, 0.0, 0.5, distance, aspect);
        for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
            for point in [axis * 5.0, axis * -5.0] {
                let seen = matrix * point.extend(1.0);
                assert!((seen.x / seen.w).abs() <= 1.0 && (seen.y / seen.w).abs() <= 1.0);
            }
        }
    }
}
