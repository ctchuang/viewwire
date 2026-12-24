//! 4 by 4 matrices for layer transforms and perspective.
//!
//! Coordinates follow the protocol: x to the right, y down, z toward the
//! display. Matrices act on column vectors, so `a.mul(&b)` applies `b` first.

use crate::value::Transform;

/// A 4 by 4 matrix stored in column-major order: element (row, column) is at
/// index `column * 4 + row`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f32; 16]);

impl Default for Mat4 {
    fn default() -> Self {
        Mat4::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4([
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]);

    /// Element at `row`, `column`.
    pub fn get(&self, row: usize, column: usize) -> f32 {
        self.0[column * 4 + row]
    }

    fn set(&mut self, row: usize, column: usize, value: f32) {
        self.0[column * 4 + row] = value;
    }

    pub fn translation(x: f32, y: f32, z: f32) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.set(0, 3, x);
        m.set(1, 3, y);
        m.set(2, 3, z);
        m
    }

    pub fn scale(x: f32, y: f32) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        m.set(0, 0, x);
        m.set(1, 1, y);
        m
    }

    /// Rotation about the x axis; positive angles bring the bottom edge
    /// closer.
    pub fn rotation_x(degrees: f32) -> Mat4 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut m = Mat4::IDENTITY;
        m.set(1, 1, cos);
        m.set(1, 2, -sin);
        m.set(2, 1, sin);
        m.set(2, 2, cos);
        m
    }

    /// Rotation about the y axis; positive angles make the right edge recede.
    pub fn rotation_y(degrees: f32) -> Mat4 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut m = Mat4::IDENTITY;
        m.set(0, 0, cos);
        m.set(0, 2, sin);
        m.set(2, 0, -sin);
        m.set(2, 2, cos);
        m
    }

    /// Rotation about the z axis; positive angles turn clockwise on screen.
    pub fn rotation_z(degrees: f32) -> Mat4 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut m = Mat4::IDENTITY;
        m.set(0, 0, cos);
        m.set(0, 1, -sin);
        m.set(1, 0, sin);
        m.set(1, 1, cos);
        m
    }

    /// Projection for an eye at `distance` in front of the origin, looking
    /// at the plane z = 0. A distance of 0 means no perspective.
    pub fn perspective(distance: f32) -> Mat4 {
        let mut m = Mat4::IDENTITY;
        if distance > 0.0 {
            m.set(3, 2, -1.0 / distance);
        }
        m
    }

    /// The matrix of `transform` for a layer of the given size, in the
    /// layer's own coordinates.
    pub fn from_transform(transform: &Transform, width: f32, height: f32) -> Mat4 {
        if *transform == Transform::default() {
            return Mat4::IDENTITY;
        }
        let [tx, ty, tz] = transform.translate;
        let [rx, ry, rz] = transform.rotate;
        let [sx, sy] = transform.scale;
        let ax = transform.anchor[0] * width;
        let ay = transform.anchor[1] * height;
        Mat4::translation(ax + tx, ay + ty, tz)
            .mul(&Mat4::rotation_x(rx))
            .mul(&Mat4::rotation_y(ry))
            .mul(&Mat4::rotation_z(rz))
            .mul(&Mat4::scale(sx, sy))
            .mul(&Mat4::translation(-ax, -ay, 0.0))
    }

    pub fn mul(&self, other: &Mat4) -> Mat4 {
        let mut out = [0.0; 16];
        for column in 0..4 {
            for row in 0..4 {
                out[column * 4 + row] = (0..4)
                    .map(|k| self.get(row, k) * other.get(k, column))
                    .sum();
            }
        }
        Mat4(out)
    }

    /// Maps the point (`x`, `y`, 0) to homogeneous coordinates.
    pub fn project(&self, x: f32, y: f32) -> [f32; 4] {
        self.apply(x, y, 0.0)
    }

    /// Maps the point (`x`, `y`, `z`) to homogeneous coordinates.
    pub fn apply(&self, x: f32, y: f32, z: f32) -> [f32; 4] {
        let m = &self.0;
        [
            m[0] * x + m[4] * y + m[8] * z + m[12],
            m[1] * x + m[5] * y + m[9] * z + m[13],
            m[2] * x + m[6] * y + m[10] * z + m[14],
            m[3] * x + m[7] * y + m[11] * z + m[15],
        ]
    }

    /// If the matrix only moves points of the plane z = 0 within the screen
    /// plane, without rotating, scaling, or projecting them, the offset.
    pub fn as_translation(&self) -> Option<(f32, f32)> {
        let plain = self.get(0, 0) == 1.0
            && self.get(1, 1) == 1.0
            && self.get(0, 1) == 0.0
            && self.get(1, 0) == 0.0
            && self.get(3, 0) == 0.0
            && self.get(3, 1) == 0.0
            && self.get(3, 3) == 1.0;
        plain.then(|| (self.get(0, 3), self.get(1, 3)))
    }

    /// The point of the plane z = 0 that maps to screen position (`x`, `y`),
    /// or `None` if there is none in front of the display, for example because
    /// the plane is seen edge-on.
    pub fn unproject(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        // Restricted to z = 0, the matrix is a 3 by 3 homography from (x, y,
        // 1) to (X, Y, W): rows 0, 1, and 3 and columns 0, 1, and 3.
        let h = |row: usize, column: usize| f64::from(self.get(row, column));
        let (a, b, c) = (h(0, 0), h(0, 1), h(0, 3));
        let (d, e, f) = (h(1, 0), h(1, 1), h(1, 3));
        let (g, i, j) = (h(3, 0), h(3, 1), h(3, 3));
        let det = a * (e * j - f * i) - b * (d * j - f * g) + c * (d * i - e * g);
        // Angles such as 90 degrees leave rounding errors of about 1e-7, so
        // the threshold is well above that.
        if det.abs() < 1e-6 {
            return None;
        }
        let (sx, sy) = (f64::from(x), f64::from(y));
        // The adjugate times (sx, sy, 1). Dividing by the determinant is not
        // needed because the result is homogeneous.
        let u = (e * j - f * i) * sx + (c * i - b * j) * sy + (b * f - c * e);
        let v = (f * g - d * j) * sx + (a * j - c * g) * sy + (c * d - a * f);
        let w = (d * i - e * g) * sx + (b * g - a * i) * sy + (a * e - b * d);
        if w.abs() < 1e-12 {
            return None;
        }
        let (lx, ly) = (u / w, v / w);
        // The point must be in front of the display.
        if g * lx + i * ly + j <= 0.0 {
            return None;
        }
        Some((lx as f32, ly as f32))
    }

    /// Whether the plane z = 0 shows its front: its x and y axes appear in
    /// their usual orientation on screen. A plane partly behind the display
    /// counts as showing its front.
    pub fn shows_front(&self, width: f32, height: f32) -> bool {
        let corners = [
            self.project(0.0, 0.0),
            self.project(width, 0.0),
            self.project(0.0, height),
        ];
        if corners.iter().any(|p| p[3] <= 0.0) {
            return true;
        }
        let [p0, p1, p2] = corners.map(|p| (p[0] / p[3], p[1] / p[3]));
        let cross = (p1.0 - p0.0) * (p2.1 - p0.1) - (p1.1 - p0.1) * (p2.0 - p0.0);
        cross >= 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_maps_depth() {
        let m = Mat4::translation(1.0, 2.0, 3.0).mul(&Mat4::rotation_y(90.0));
        let [x, y, z, w] = m.apply(0.0, 0.0, 10.0);
        // Rotating about y by 90 degrees turns +z into +x.
        assert!((x - 11.0).abs() < 1e-4, "{x}");
        assert!((y - 2.0).abs() < 1e-4, "{y}");
        assert!((z - 3.0).abs() < 1e-4, "{z}");
        assert_eq!(w, 1.0);
    }

    fn screen(m: &Mat4, x: f32, y: f32) -> (f32, f32) {
        let [px, py, _, w] = m.project(x, y);
        (px / w, py / w)
    }

    fn close(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn rotation_z_turns_clockwise_on_screen() {
        let m = Mat4::rotation_z(90.0);
        // With y down, the point to the right moves below.
        assert!(close(screen(&m, 1.0, 0.0), (0.0, 1.0)));
    }

    #[test]
    fn transform_rotates_about_the_anchor() {
        let transform = Transform {
            rotate: [0.0, 0.0, 90.0],
            ..Transform::default()
        };
        let m = Mat4::from_transform(&transform, 100.0, 50.0);
        assert!(close(screen(&m, 50.0, 25.0), (50.0, 25.0)));
        // The top-left corner swings around the center.
        assert!(close(screen(&m, 0.0, 0.0), (75.0, -25.0)));
    }

    #[test]
    fn perspective_enlarges_what_is_closer() {
        let closer = Mat4::perspective(1000.0).mul(&Mat4::translation(0.0, 0.0, 500.0));
        assert!(close(screen(&closer, 10.0, 0.0), (20.0, 0.0)));
        let farther = Mat4::perspective(1000.0).mul(&Mat4::translation(0.0, 0.0, -1000.0));
        assert!(close(screen(&farther, 10.0, 0.0), (5.0, 0.0)));
    }

    #[test]
    fn unproject_inverts_project() {
        let m = Mat4::translation(40.0, 30.0, 0.0)
            .mul(&Mat4::perspective(800.0))
            .mul(&Mat4::rotation_y(50.0))
            .mul(&Mat4::rotation_x(-20.0));
        let (sx, sy) = screen(&m, 12.0, 34.0);
        let (x, y) = m.unproject(sx, sy).unwrap();
        assert!(close((x, y), (12.0, 34.0)));
    }

    #[test]
    fn edge_on_plane_cannot_be_unprojected() {
        assert_eq!(Mat4::rotation_y(90.0).unproject(0.0, 0.0), None);
    }

    #[test]
    fn half_turn_shows_the_back() {
        assert!(Mat4::IDENTITY.shows_front(10.0, 10.0));
        assert!(!Mat4::rotation_y(180.0).shows_front(10.0, 10.0));
        assert!(!Mat4::rotation_x(120.0).shows_front(10.0, 10.0));
        // A quarter turn about z is still the front.
        assert!(Mat4::rotation_z(90.0).shows_front(10.0, 10.0));
    }

    #[test]
    fn recognizes_plain_translations() {
        assert_eq!(
            Mat4::translation(3.0, 4.0, 5.0).as_translation(),
            Some((3.0, 4.0))
        );
        assert_eq!(Mat4::rotation_z(10.0).as_translation(), None);
    }
}
