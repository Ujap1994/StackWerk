//! Similarity transforms (shift, rotation, scale) and image warping.

use stackwerk_core::Image;

/// A similarity transform about the image center: a point `p` of the scene
/// appears at `scale · R(rotation) · (p − c) + c + (dx, dy)` in the frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Similarity {
    /// Horizontal shift in pixels.
    pub dx: f64,
    /// Vertical shift in pixels.
    pub dy: f64,
    /// Rotation in degrees (counter-clockwise in image coordinates).
    pub rotation_degrees: f64,
    /// Magnification (1 = none).
    pub scale: f64,
}

impl Default for Similarity {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Similarity {
    /// No change.
    pub const IDENTITY: Self = Self {
        dx: 0.0,
        dy: 0.0,
        rotation_degrees: 0.0,
        scale: 1.0,
    };

    /// Where a scene point lands in the frame.
    #[must_use]
    pub fn apply(&self, (x, y): (f64, f64), center: (f64, f64)) -> (f64, f64) {
        let (sin, cos) = self.rotation_degrees.to_radians().sin_cos();
        let (px, py) = (x - center.0, y - center.1);
        (
            self.scale * (cos * px - sin * py) + center.0 + self.dx,
            self.scale * (sin * px + cos * py) + center.1 + self.dy,
        )
    }

    /// The scene point that lands on frame point `(x, y)`.
    #[must_use]
    pub fn invert(&self, (x, y): (f64, f64), center: (f64, f64)) -> (f64, f64) {
        let (sin, cos) = self.rotation_degrees.to_radians().sin_cos();
        let (px, py) = (x - center.0 - self.dx, y - center.1 - self.dy);
        (
            (cos * px + sin * py) / self.scale + center.0,
            (-sin * px + cos * py) / self.scale + center.1,
        )
    }
}

/// The image center in pixel coordinates (pixel centers at integers).
#[must_use]
pub fn center(width: usize, height: usize) -> (f64, f64) {
    ((width as f64 - 1.0) / 2.0, (height as f64 - 1.0) / 2.0)
}

/// Bilinear sample of a plane at a fractional position (clamp to edge).
#[must_use]
pub fn sample(plane: &[f32], width: usize, height: usize, (x, y): (f64, f64)) -> f32 {
    let x = x.clamp(0.0, width as f64 - 1.0);
    let y = y.clamp(0.0, height as f64 - 1.0);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
    let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
    let at = |xx: usize, yy: usize| plane[yy * width + xx];
    let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
    let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
    top * (1.0 - fy) + bottom * fy
}

/// Renders the frame that `transform` makes of `image` (channels listed in
/// `per_channel` get their own transform, for chromatic aberration).
///
/// # Panics
///
/// Never: the output has the input's size.
#[must_use]
pub fn warp(image: &Image, transform: &Similarity, per_channel: &[(usize, Similarity)]) -> Image {
    let (w, h) = (image.width(), image.height());
    let c = center(w, h);
    let planes = (0..image.channels())
        .map(|channel| {
            let t = per_channel
                .iter()
                .find(|(ch, _)| *ch == channel)
                .map_or(*transform, |(_, t)| *t);
            let plane = image.plane(channel);
            (0..w * h)
                .map(|i| sample(plane, w, h, t.invert(((i % w) as f64, (i / w) as f64), c)))
                .collect()
        })
        .collect();
    Image::from_planes(w, h, planes).expect("same size")
}

/// How far apart two transforms put the image corners: the largest corner
/// displacement in pixels.
#[must_use]
pub fn corner_error(a: &Similarity, b: &Similarity, width: usize, height: usize) -> f64 {
    let c = center(width, height);
    let (right, bottom) = (width as f64 - 1.0, height as f64 - 1.0);
    [(0.0, 0.0), (right, 0.0), (0.0, bottom), (right, bottom)]
        .iter()
        .map(|&corner| {
            let (ax, ay) = a.apply(corner, c);
            let (bx, by) = b.apply(corner, c);
            (ax - bx).hypot(ay - by)
        })
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_and_invert_are_inverse() {
        let t = Similarity {
            dx: 1.5,
            dy: -2.25,
            rotation_degrees: 3.0,
            scale: 1.02,
        };
        let c = center(101, 51);
        let p = (12.0, 40.0);
        let (bx, by) = t.invert(t.apply(p, c), c);
        assert!((bx - p.0).abs() < 1e-9);
        assert!((by - p.1).abs() < 1e-9);
        assert_eq!(Similarity::default(), Similarity::IDENTITY);
        assert_eq!(Similarity::IDENTITY.apply(p, c), p);
    }

    #[test]
    fn integer_shifts_move_pixels() {
        let plane: Vec<f32> = (0..25).map(|v| v as f32).collect();
        let image = Image::from_planes(5, 5, vec![plane]).unwrap();
        let shifted = warp(
            &image,
            &Similarity {
                dx: 1.0,
                dy: 0.0,
                ..Similarity::IDENTITY
            },
            &[],
        );
        assert_eq!(shifted.get(0, 3, 2), image.get(0, 2, 2));
        assert_eq!(shifted.get(0, 0, 2), image.get(0, 0, 2)); // clamped edge
        assert_eq!(warp(&image, &Similarity::IDENTITY, &[]), image);
    }

    #[test]
    fn channels_can_have_their_own_transform() {
        let image = Image::from_planes(3, 1, vec![vec![0.0, 1.0, 2.0]; 2]).unwrap();
        let right = Similarity {
            dx: 1.0,
            ..Similarity::IDENTITY
        };
        let out = warp(&image, &Similarity::IDENTITY, &[(1, right)]);
        assert_eq!(out.plane(0), &[0.0, 1.0, 2.0]);
        assert_eq!(out.plane(1), &[0.0, 0.0, 1.0]);
    }

    #[test]
    fn samples_bilinearly() {
        let plane = [0.0, 1.0, 2.0, 3.0];
        assert_eq!(sample(&plane, 2, 2, (0.5, 0.5)), 1.5);
        assert_eq!(sample(&plane, 2, 2, (-3.0, 9.0)), 2.0);
    }

    #[test]
    fn measures_corner_displacement() {
        let shift = Similarity {
            dx: 3.0,
            dy: 4.0,
            ..Similarity::IDENTITY
        };
        assert!((corner_error(&shift, &Similarity::IDENTITY, 10, 10) - 5.0).abs() < 1e-12);
        let zoom = Similarity {
            scale: 1.01,
            ..Similarity::IDENTITY
        };
        let expected = 0.01 * (49.5f64).hypot(49.5);
        assert!((corner_error(&zoom, &Similarity::IDENTITY, 100, 100) - expected).abs() < 1e-9);
    }
}
