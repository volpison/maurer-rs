// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! An orbit camera: a matrix from a target, two angles and a distance.

use glam::{DMat4, DVec3, DVec4};

/// Vertical, in radians.
pub const FIELD_OF_VIEW: f64 = std::f64::consts::FRAC_PI_4;

/// How far to stand so that a sphere of this radius fits the view, with a small margin.
pub fn framing_distance(radius: f64, aspect: f64) -> f64 {
    let half = ((FIELD_OF_VIEW / 2.0).tan() * aspect.min(1.0)).atan();
    radius / half.sin() * 1.1
}

/// The matrix from the building to the screen. Angles in radians, z up.
/// Pitch must stay below 90 degrees.
pub fn view_projection(target: DVec3, yaw: f64, pitch: f64, distance: f64, aspect: f64) -> DMat4 {
    let back = DVec3::new(
        pitch.cos() * yaw.cos(),
        pitch.cos() * yaw.sin(),
        pitch.sin(),
    );
    let eye = target + back * distance;
    let right = DVec3::Z.cross(back).normalize();
    let up = back.cross(right);

    // Written row by row, then transposed into the column order of glam.
    let view = DMat4::from_cols(
        right.extend(-right.dot(eye)),
        up.extend(-up.dot(eye)),
        back.extend(-back.dot(eye)),
        DVec4::W,
    )
    .transpose();

    let (near, far) = (distance / 100.0, distance * 10.0);
    let focal = 1.0 / (FIELD_OF_VIEW / 2.0).tan();
    let lens = DMat4::from_cols(
        DVec4::new(focal / aspect, 0.0, 0.0, 0.0),
        DVec4::new(0.0, focal, 0.0, 0.0),
        DVec4::new(
            0.0,
            0.0,
            (far + near) / (near - far),
            2.0 * far * near / (near - far),
        ),
        DVec4::new(0.0, 0.0, -1.0, 0.0),
    )
    .transpose();
    lens * view
}
