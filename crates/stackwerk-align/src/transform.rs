//! Planar transforms as 3 × 3 matrices in pixel coordinates.
//!
//! A transform maps a point of the **reference** frame to where the same
//! scene point appears in another frame: `frame(T(p)) ≈ reference(p)`.

/// A projective transform (homography); similarities and affine transforms
/// are special cases.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform(pub [[f64; 3]; 3]);

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    /// No change.
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    /// A shift by `(dx, dy)`.
    #[must_use]
    pub const fn translation(dx: f64, dy: f64) -> Self {
        Self([[1.0, 0.0, dx], [0.0, 1.0, dy], [0.0, 0.0, 1.0]])
    }

    /// Rotation by `degrees` and magnification `scale` about `center`,
    /// followed by a shift `(dx, dy)`.
    #[must_use]
    pub fn similarity(degrees: f64, scale: f64, center: (f64, f64), (dx, dy): (f64, f64)) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (a, b) = (scale * cos, scale * sin);
        Self([
            [a, -b, center.0 - a * center.0 + b * center.1 + dx],
            [b, a, center.1 - b * center.0 - a * center.1 + dy],
            [0.0, 0.0, 1.0],
        ])
    }

    /// Where `point` lands.
    #[must_use]
    pub fn apply(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let m = &self.0;
        let w = m[2][0] * x + m[2][1] * y + m[2][2];
        (
            (m[0][0] * x + m[0][1] * y + m[0][2]) / w,
            (m[1][0] * x + m[1][1] * y + m[1][2]) / w,
        )
    }

    /// `self` after `first`: `(self ∘ first)(p) = self(first(p))`.
    #[must_use]
    pub fn then(&self, first: &Self) -> Self {
        let (a, b) = (&self.0, &first.0);
        let mut out = [[0.0; 3]; 3];
        for (i, row) in out.iter_mut().enumerate() {
            for (j, value) in row.iter_mut().enumerate() {
                *value = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        Self(out).normalized()
    }

    /// The inverse transform, or `None` if it is singular.
    #[must_use]
    pub fn inverse(&self) -> Option<Self> {
        let m = &self.0;
        let cofactor = |r0: usize, r1: usize, c0: usize, c1: usize| {
            m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
        };
        let det = m[0][0] * cofactor(1, 2, 1, 2) - m[0][1] * cofactor(1, 2, 0, 2)
            + m[0][2] * cofactor(1, 2, 0, 1);
        if det.abs() < 1e-12 {
            return None;
        }
        let inv = [
            [
                cofactor(1, 2, 1, 2),
                -cofactor(0, 2, 1, 2),
                cofactor(0, 1, 1, 2),
            ],
            [
                -cofactor(1, 2, 0, 2),
                cofactor(0, 2, 0, 2),
                -cofactor(0, 1, 0, 2),
            ],
            [
                cofactor(1, 2, 0, 1),
                -cofactor(0, 2, 0, 1),
                cofactor(0, 1, 0, 1),
            ],
        ];
        Some(Self(inv.map(|row| row.map(|v| v / det))).normalized())
    }

    /// Scales the matrix so the bottom-right entry is 1.
    #[must_use]
    pub fn normalized(self) -> Self {
        let w = self.0[2][2];
        Self(self.0.map(|row| row.map(|v| v / w)))
    }

    /// The same transform for images scaled by `factor` (pyramid levels).
    #[must_use]
    pub fn rescaled(&self, factor: f64) -> Self {
        let scale = Self([[factor, 0.0, 0.0], [0.0, factor, 0.0], [0.0, 0.0, 1.0]]);
        let unscale = Self([
            [1.0 / factor, 0.0, 0.0],
            [0.0, 1.0 / factor, 0.0],
            [0.0, 0.0, 1.0],
        ]);
        scale.then(self).then(&unscale)
    }

    /// The largest distance between where the two transforms put the corners
    /// of a `width × height` image, in pixels.
    #[must_use]
    pub fn corner_distance(&self, other: &Self, width: usize, height: usize) -> f64 {
        let (right, bottom) = (width as f64 - 1.0, height as f64 - 1.0);
        [(0.0, 0.0), (right, 0.0), (0.0, bottom), (right, bottom)]
            .iter()
            .map(|&corner| {
                let (ax, ay) = self.apply(corner);
                let (bx, by) = other.apply(corner);
                (ax - bx).hypot(ay - by)
            })
            .fold(0.0, f64::max)
    }

    /// Rotation in degrees and scale of the linear part (exact for similarities).
    #[must_use]
    pub fn rotation_and_scale(&self) -> (f64, f64) {
        let m = &self.0;
        let (a, b) = (
            f64::midpoint(m[0][0], m[1][1]),
            f64::midpoint(m[1][0], -m[0][1]),
        );
        (b.atan2(a).to_degrees(), a.hypot(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: (f64, f64), b: (f64, f64)) -> bool {
        (a.0 - b.0).hypot(a.1 - b.1) < 1e-9
    }

    #[test]
    fn composes_and_inverts() {
        let t = Transform::similarity(2.0, 1.03, (50.0, 40.0), (1.5, -0.5));
        let u = Transform::translation(3.0, 4.0);
        let p = (10.0, 20.0);
        assert!(close(t.then(&u).apply(p), t.apply(u.apply(p))));
        let back = t.inverse().unwrap();
        assert!(close(back.apply(t.apply(p)), p));
        assert!(close(t.then(&back).apply(p), p));
        assert_eq!(Transform::default(), Transform::IDENTITY);
        let singular = Transform([[1.0, 2.0, 0.0], [2.0, 4.0, 0.0], [0.0, 0.0, 1.0]]);
        assert_eq!(singular.inverse(), None);
    }

    #[test]
    fn similarities_turn_about_the_center() {
        let t = Transform::similarity(90.0, 2.0, (5.0, 5.0), (0.0, 0.0));
        assert!(close(t.apply((5.0, 5.0)), (5.0, 5.0)));
        assert!(close(t.apply((6.0, 5.0)), (5.0, 7.0)));
        let (degrees, scale) = t.rotation_and_scale();
        assert!((degrees - 90.0).abs() < 1e-9);
        assert!((scale - 2.0).abs() < 1e-9);
    }

    #[test]
    fn projective_points_are_divided() {
        let t = Transform([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.001, 0.0, 1.0]]);
        let (x, _) = t.apply((100.0, 0.0));
        assert!((x - 100.0 / 1.1).abs() < 1e-9);
        let scaled = Transform([[2.0, 0.0, 4.0], [0.0, 2.0, 0.0], [0.0, 0.0, 2.0]]).normalized();
        assert_eq!(scaled, Transform::translation(2.0, 0.0));
    }

    #[test]
    fn rescales_for_pyramid_levels() {
        let t = Transform::translation(4.0, -2.0);
        assert!(close(t.rescaled(0.5).apply((0.0, 0.0)), (2.0, -1.0)));
        let s = Transform::similarity(1.0, 1.01, (0.0, 0.0), (0.0, 0.0));
        assert!(close(
            s.rescaled(0.25).apply((10.0, 0.0)),
            s.apply((10.0, 0.0))
        ));
    }

    #[test]
    fn corner_distance() {
        let shift = Transform::translation(3.0, 4.0);
        assert!((shift.corner_distance(&Transform::IDENTITY, 10, 10) - 5.0).abs() < 1e-12);
    }
}
