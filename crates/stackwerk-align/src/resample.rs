//! Resampling of frames into the reference geometry.

use rayon::prelude::*;
use stackwerk_core::Image;

use crate::stack::FrameAlignment;

/// The interpolation kernel used when frames are resampled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Interpolation {
    /// 2 × 2 taps; softest, no overshoot.
    Bilinear,
    /// 4 × 4 taps, Catmull–Rom cubic (E. Catmull, R. Rom, "A class of local
    /// interpolating splines", 1974); sharp with little overshoot.
    #[default]
    Bicubic,
    /// 6 × 6 taps, Lanczos window (C. E. Duchon, "Lanczos filtering in one
    /// and two dimensions", J. Applied Meteorology 18, 1979); sharpest.
    Lanczos3,
}

impl Interpolation {
    /// Half the kernel width in pixels.
    fn radius(self) -> isize {
        match self {
            Self::Bilinear => 1,
            Self::Bicubic => 2,
            Self::Lanczos3 => 3,
        }
    }

    /// The kernel weight at distance `d`.
    fn weight(self, d: f64) -> f64 {
        let d = d.abs();
        match self {
            Self::Bilinear => (1.0 - d).max(0.0),
            Self::Bicubic if d < 1.0 => (1.5 * d - 2.5) * d * d + 1.0,
            Self::Bicubic if d < 2.0 => ((-0.5 * d + 2.5) * d - 4.0) * d + 2.0,
            Self::Lanczos3 if d < 1e-9 => 1.0,
            Self::Lanczos3 if d < 3.0 => {
                let x = std::f64::consts::PI * d;
                3.0 * x.sin() * (x / 3.0).sin() / (x * x)
            }
            Self::Bicubic | Self::Lanczos3 => 0.0,
        }
    }

    /// Normalized weights for the taps starting at `floor(x) − radius + 1`.
    fn weights(self, t: f64) -> [f64; 6] {
        let radius = self.radius();
        let mut out = [0.0; 6];
        let mut sum = 0.0;
        for (k, w) in out.iter_mut().enumerate().take((2 * radius) as usize) {
            *w = self.weight(k as f64 + 1.0 - radius as f64 - t);
            sum += *w;
        }
        for w in &mut out {
            *w /= sum;
        }
        out
    }
}

/// Samples a plane at a fractional position (clamped to the border).
#[must_use]
pub fn sample(
    plane: &[f32],
    width: usize,
    height: usize,
    (x, y): (f64, f64),
    kind: Interpolation,
) -> f32 {
    let radius = kind.radius();
    let (fx, fy) = (x.floor(), y.floor());
    let (wx, wy) = (kind.weights(x - fx), kind.weights(y - fy));
    let (x0, y0) = (fx as isize + 1 - radius, fy as isize + 1 - radius);
    let (max_x, max_y) = (width as isize - 1, height as isize - 1);
    let taps = (2 * radius) as usize;
    let mut sum = 0.0;
    for (j, wyj) in wy.iter().enumerate().take(taps) {
        let row = (y0 + j as isize).clamp(0, max_y) as usize * width;
        let mut acc = 0.0;
        for (i, wxi) in wx.iter().enumerate().take(taps) {
            acc += wxi * f64::from(plane[row + (x0 + i as isize).clamp(0, max_x) as usize]);
        }
        sum += wyj * acc;
    }
    sum as f32
}

/// A frame resampled into the reference geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct Warped {
    /// The aligned image (exposure and chromatic aberration corrected).
    pub image: Image,
    /// Whether each pixel had frame data (false where the frame did not
    /// reach after the transform).
    pub valid: Vec<bool>,
}

/// Resamples `image` with its alignment: geometry, chromatic aberration and
/// exposure. Negative values from kernel overshoot are clipped to zero.
///
/// # Panics
///
/// Never: the output planes always have the input size.
#[must_use]
pub fn warp_frame(image: &Image, alignment: &FrameAlignment, kind: Interpolation) -> Warped {
    let (w, h) = (image.width(), image.height());
    let t = alignment.transform;
    let (max_x, max_y) = (w as f64 - 1.0 + 1e-6, h as f64 - 1.0 + 1e-6);
    let mut valid = vec![false; w * h];
    valid.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, v) in row.iter_mut().enumerate() {
            let (fx, fy) = t.apply((x as f64, y as f64));
            *v = fx >= -1e-6 && fy >= -1e-6 && fx <= max_x && fy <= max_y;
        }
    });
    let planes = (0..image.channels())
        .map(|c| {
            let radial = match alignment.chromatic.filter(|_| image.channels() >= 3) {
                Some(ca) if c == 0 => Some(ca.red),
                Some(ca) if c == 2 => Some(ca.blue),
                _ => None,
            };
            let exposure = alignment.exposure.get(c).copied().unwrap_or_default();
            let source = image.plane(c);
            let mut out = vec![0.0f32; w * h];
            out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                for (x, value) in row.iter_mut().enumerate() {
                    let mut q = t.apply((x as f64, y as f64));
                    if let Some(r) = radial {
                        q = r.apply(q, w, h);
                    }
                    *value = exposure.correct(sample(source, w, h, q, kind)).max(0.0);
                }
            });
            out
        })
        .collect();
    let image = Image::from_planes(w, h, planes).expect("planes of the input size");
    Warped { image, valid }
}

/// Copies `source` into `target` wherever `valid` is false.
///
/// # Panics
///
/// If the images differ in size or channels.
pub fn fill_invalid(target: &mut Image, valid: &[bool], source: &Image) {
    assert!(
        (target.width(), target.height(), target.channels())
            == (source.width(), source.height(), source.channels()),
        "images must match"
    );
    for c in 0..target.channels() {
        let from = source.plane(c);
        for ((value, &ok), &replacement) in target.plane_mut(c).iter_mut().zip(valid).zip(from) {
            if !ok {
                *value = replacement;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chromatic::{ChromaticAberration, Radial};
    use crate::exposure::Exposure;
    use crate::transform::Transform;

    fn ramp() -> Image {
        Image::from_planes(
            8,
            6,
            vec![(0..48).map(|i| (i % 8) as f32 / 8.0 + 0.1).collect(); 3],
        )
        .unwrap()
    }

    #[test]
    fn kernels_reproduce_linear_ramps() {
        let image = ramp();
        for kind in [
            Interpolation::Bilinear,
            Interpolation::Bicubic,
            Interpolation::Lanczos3,
        ] {
            let value = sample(image.plane(0), 8, 6, (3.25, 2.5), kind);
            // Lanczos reproduces ramps only approximately.
            let tolerance = if kind == Interpolation::Lanczos3 {
                5e-3
            } else {
                1e-6
            };
            assert!(
                (value - (3.25 / 8.0 + 0.1)).abs() < tolerance,
                "{kind:?} {value}"
            );
            let exact = sample(image.plane(0), 8, 6, (5.0, 1.0), kind);
            assert!((exact - (5.0 / 8.0 + 0.1)).abs() < 1e-6, "{kind:?}");
        }
        assert_eq!(Interpolation::default(), Interpolation::Bicubic);
        assert_eq!(Interpolation::Bicubic.weight(2.5), 0.0);
        assert_eq!(Interpolation::Lanczos3.weight(3.5), 0.0);
        // Clamped at the border.
        assert!(
            (sample(image.plane(0), 8, 6, (-5.0, -5.0), Interpolation::Bicubic) - 0.1).abs() < 1e-6
        );
    }

    #[test]
    fn warps_with_exposure_and_validity() {
        let image = ramp();
        let alignment = FrameAlignment {
            transform: Transform::translation(1.0, 0.0),
            exposure: vec![Exposure {
                gain: 2.0,
                offset: 0.0,
            }],
            ..FrameAlignment::reference(0, 3)
        };
        let warped = warp_frame(&image, &alignment, Interpolation::Bicubic);
        assert!((warped.image.get(0, 2, 2) - f32::midpoint(3.0 / 8.0, 0.1)).abs() < 1e-6);
        assert!((warped.image.get(1, 2, 2) - (3.0 / 8.0 + 0.1)).abs() < 1e-6);
        assert!(warped.valid[6]);
        assert!(!warped.valid[7]);
    }

    #[test]
    fn corrects_chromatic_aberration_per_channel() {
        let image = ramp();
        let ca = ChromaticAberration {
            red: Radial { a: 0.1, b: 0.0 },
            blue: Radial { a: -0.1, b: 0.0 },
        };
        let alignment = FrameAlignment {
            chromatic: Some(ca),
            ..FrameAlignment::reference(0, 3)
        };
        let warped = warp_frame(&image, &alignment, Interpolation::Bilinear);
        let (r, g, b) = (
            warped.image.get(0, 7, 3),
            warped.image.get(1, 7, 3),
            warped.image.get(2, 7, 3),
        );
        assert!(r > g - 1e-6, "{r} {g}");
        assert!(b < g, "{b} {g}");
        let gray = Image::from_planes(8, 6, vec![vec![0.5; 48]]).unwrap();
        let alignment = FrameAlignment {
            chromatic: Some(ca),
            exposure: Vec::new(),
            ..FrameAlignment::reference(0, 1)
        };
        assert_eq!(
            warp_frame(&gray, &alignment, Interpolation::Bicubic).image,
            gray
        );
    }

    #[test]
    fn negative_overshoot_is_clipped() {
        let mut spike = vec![0.0f32; 64];
        spike[27] = 1.0;
        let image = Image::from_planes(8, 8, vec![spike]).unwrap();
        let alignment = FrameAlignment {
            transform: Transform::translation(0.5, 0.5),
            ..FrameAlignment::reference(0, 1)
        };
        let warped = warp_frame(&image, &alignment, Interpolation::Lanczos3);
        assert!(warped.image.plane(0).iter().all(|&v| v >= 0.0));
    }

    #[test]
    fn fills_invalid_pixels() {
        let mut target = Image::from_planes(2, 1, vec![vec![1.0, 2.0]]).unwrap();
        let source = Image::from_planes(2, 1, vec![vec![5.0, 6.0]]).unwrap();
        fill_invalid(&mut target, &[true, false], &source);
        assert_eq!(target.plane(0), &[1.0, 6.0]);
    }

    #[test]
    #[should_panic(expected = "images must match")]
    fn fill_needs_matching_images() {
        let mut target = Image::from_planes(2, 1, vec![vec![1.0, 2.0]]).unwrap();
        fill_invalid(
            &mut target,
            &[true, true],
            &Image::from_planes(1, 1, vec![vec![0.0]]).unwrap(),
        );
    }
}
