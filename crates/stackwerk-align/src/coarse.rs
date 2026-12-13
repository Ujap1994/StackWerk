//! Coarse alignment on a small pyramid level: rotation and scale from the
//! Fourier–Mellin transform, then the remaining shift from phase
//! correlation. The result only has to be close enough for ECC to converge.

use crate::ecc::MotionModel;
use crate::fourier_mellin::{RotationScale, rotation_and_scale};
use crate::phase::phase_correlation;
use crate::plane::Plane;
use crate::transform::Transform;

/// Rotations beyond this many degrees are treated as failed estimates.
const MAX_ROTATION: f64 = 15.0;
/// Plausible magnifications between two frames of a stack.
const SCALES: std::ops::RangeInclusive<f64> = 0.8..=1.25;
/// The weakest Fourier–Mellin peak that is trusted.
const MIN_PEAK: f64 = 0.02;

/// A coarse estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coarse {
    /// Reference → frame transform in the pixels of the planes given.
    pub transform: Transform,
    /// Height of the phase-correlation peak (0 to 1).
    pub peak: f64,
}

/// Whether a Fourier–Mellin estimate can be trusted.
fn plausible(estimate: &RotationScale) -> bool {
    estimate.peak >= MIN_PEAK
        && estimate.degrees.abs() <= MAX_ROTATION
        && SCALES.contains(&estimate.scale)
}

/// `out(p) = plane(t(p))`, bilinear and clamped to the border.
pub(crate) fn resample(plane: &Plane, t: &Transform) -> Plane {
    let w = plane.width;
    let data = (0..w * plane.height)
        .map(|i| {
            let (x, y) = t.apply(((i % w) as f64, (i / w) as f64));
            plane.sample(x, y)
        })
        .collect();
    Plane::new(w, plane.height, data)
}

/// Estimates the reference → frame transform of two equally sized planes.
///
/// # Panics
///
/// If the planes differ in size.
#[must_use]
pub fn coarse_estimate(reference: &Plane, frame: &Plane, model: MotionModel) -> Coarse {
    assert!(
        (reference.width, reference.height) == (frame.width, frame.height),
        "planes must have the same size"
    );
    let center = (
        (reference.width as f64 - 1.0) / 2.0,
        (reference.height as f64 - 1.0) / 2.0,
    );
    let mut rotation = Transform::IDENTITY;
    if model != MotionModel::Translation && reference.width.min(reference.height) >= 16 {
        let estimate = rotation_and_scale(reference, frame);
        if plausible(&estimate) {
            rotation = Transform::similarity(estimate.degrees, estimate.scale, center, (0.0, 0.0));
        }
    }
    let aligned = if rotation == Transform::IDENTITY {
        frame.clone()
    } else {
        resample(frame, &rotation)
    };
    let shift = phase_correlation(reference, &aligned);
    Coarse {
        transform: rotation.then(&Transform::translation(shift.dx, shift.dy)),
        peak: shift.peak,
    }
}

#[cfg(test)]
mod tests {
    use stackwerk_lab::warp::{Similarity, warp};
    use stackwerk_lab::{SceneKind, render};

    use super::*;

    fn pair(moved: &Similarity) -> (Plane, Plane, Transform) {
        let image = render(SceneKind::Hairs, 256, 192, 9).sharp;
        let truth = Transform::similarity(
            moved.rotation_degrees,
            moved.scale,
            (127.5, 95.5),
            (moved.dx, moved.dy),
        );
        (
            Plane::luminance(&image),
            Plane::luminance(&warp(&image, moved, &[])),
            truth,
        )
    }

    #[test]
    fn finds_rotation_scale_and_shift() {
        let (reference, frame, truth) = pair(&Similarity {
            dx: 6.0,
            dy: -3.0,
            rotation_degrees: 4.0,
            scale: 1.05,
        });
        let coarse = coarse_estimate(&reference, &frame, MotionModel::Similarity);
        let error = coarse.transform.corner_distance(&truth, 256, 192);
        assert!(error < 1.5, "{error} {coarse:?}");
        assert!(coarse.peak > 0.05);
    }

    #[test]
    fn translation_only_skips_rotation() {
        let (reference, frame, truth) = pair(&Similarity {
            dx: -4.5,
            dy: 2.0,
            ..Similarity::IDENTITY
        });
        let coarse = coarse_estimate(&reference, &frame, MotionModel::Translation);
        assert!(coarse.transform.corner_distance(&truth, 256, 192) < 0.3);
        let tiny = Plane::new(8, 8, (0..64).map(|i| (i % 7) as f32).collect());
        let small = coarse_estimate(&tiny, &tiny, MotionModel::Similarity);
        assert!(small.transform.corner_distance(&Transform::IDENTITY, 8, 8) < 1e-6);
    }

    #[test]
    fn plausibility() {
        let good = RotationScale {
            degrees: 2.0,
            scale: 1.02,
            peak: 0.3,
        };
        assert!(plausible(&good));
        assert!(!plausible(&RotationScale {
            peak: 0.001,
            ..good
        }));
        assert!(!plausible(&RotationScale {
            degrees: 30.0,
            ..good
        }));
        assert!(!plausible(&RotationScale { scale: 1.5, ..good }));
    }

    #[test]
    fn implausible_rotations_are_ignored() {
        let (reference, frame, _) = pair(&Similarity {
            rotation_degrees: 40.0,
            ..Similarity::IDENTITY
        });
        let coarse = coarse_estimate(&reference, &frame, MotionModel::Similarity);
        let (degrees, _) = coarse.transform.rotation_and_scale();
        assert!(degrees.abs() < 1e-9);
    }

    #[test]
    #[should_panic(expected = "planes must have the same size")]
    fn sizes_must_match() {
        let _ = coarse_estimate(
            &Plane::new(2, 2, vec![0.0; 4]),
            &Plane::new(2, 1, vec![0.0; 2]),
            MotionModel::Similarity,
        );
    }
}
