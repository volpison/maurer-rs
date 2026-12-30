// SPDX-FileCopyrightText: 2026 Nick Volpison (aka Nelson Volpiano Neto) and contributors
// SPDX-License-Identifier: MIT
//! An orbit camera: a matrix from a target, two angles and a distance.

use glam::{DMat4, DVec3, DVec4};

use crate::Vertex;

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

/// Where the camera is: it circles a target. Both builds of the viewer move it the same way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    pub target: DVec3,
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
    /// How far the wheel can move away. Grows with a very large building.
    pub farthest: f64,
}

const FARTHEST: f64 = 100_000.0;

impl Default for Orbit {
    fn default() -> Self {
        Self {
            target: DVec3::new(4.0, 3.0, 1.0),
            yaw: (-60.0f64).to_radians(),
            pitch: 35.0f64.to_radians(),
            distance: 18.0,
            farthest: FARTHEST,
        }
    }
}

impl Orbit {
    /// The mouse was dragged by this many pixels.
    pub fn drag(&mut self, x: f64, y: f64) {
        self.yaw -= x * 0.01;
        self.pitch = (self.pitch + y * 0.01).clamp(5.0f64.to_radians(), 89.0f64.to_radians());
    }

    /// The wheel was turned; positive is towards the building.
    pub fn zoom(&mut self, scroll: f64) {
        self.distance = (self.distance * 0.997f64.powf(scroll)).clamp(2.0, self.farthest);
    }

    /// Point at the whole mesh, keeping the angles. An empty mesh changes nothing.
    pub fn frame(&mut self, mesh: &[Vertex], aspect: f64) {
        let mut low = DVec3::INFINITY;
        let mut high = DVec3::NEG_INFINITY;
        for vertex in mesh {
            let point = DVec3::new(vertex[0], vertex[1], vertex[2]);
            low = low.min(point);
            high = high.max(point);
        }
        if !mesh.is_empty() {
            self.target = (low + high) / 2.0;
            self.distance = framing_distance((high - low).length() / 2.0, aspect).max(8.0);
            self.farthest = (self.distance * 10.0).max(FARTHEST);
        }
    }

    pub fn matrix(&self, aspect: f64) -> DMat4 {
        view_projection(self.target, self.yaw, self.pitch, self.distance, aspect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_never_tips_the_camera_over() {
        let mut orbit = Orbit::default();
        orbit.drag(0.0, 10_000.0);
        assert!(orbit.pitch <= 89.0f64.to_radians());
        orbit.drag(0.0, -10_000.0);
        assert!(orbit.pitch >= 5.0f64.to_radians());
    }

    #[test]
    fn zoom_keeps_a_very_large_building_in_view() {
        let mut orbit = Orbit::default();
        orbit.frame(
            &[
                [0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                [100_000.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            ],
            1.0,
        );
        let framed = orbit.distance;
        assert!(framed > 100_000.0);
        orbit.zoom(0.0);
        assert_eq!(orbit.distance, framed);
        orbit.zoom(-10.0);
        assert!(orbit.distance > framed);
    }

    #[test]
    fn framing_looks_at_the_middle() {
        let mut orbit = Orbit::default();
        orbit.frame(
            &[
                [0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                [20.0, 10.0, 4.0, 0.0, 0.0, 1.0],
            ],
            1.0,
        );
        assert_eq!(orbit.target, DVec3::new(10.0, 5.0, 2.0));
        assert!(orbit.distance > 8.0);
    }
}
