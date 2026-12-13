//! Rotation and scale from the Fourier–Mellin transform: the magnitude of the
//! Fourier spectrum ignores shifts, and in log-polar coordinates a rotation
//! and a scale become shifts that phase correlation finds (B. S. Reddy,
//! B. N. Chatterji, "An FFT-based technique for translation, rotation, and
//! scale-invariant image registration", IEEE TIP 5(8), 1996).

use rustfft::num_complex::Complex32;

use crate::phase::{correlate, fft2, peak, windowed};
use crate::plane::Plane;

/// Angle samples over 180°.
const ANGLES: usize = 720;
/// Log-radius samples.
const RADII: usize = 256;

/// A rotation and scale estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationScale {
    /// Rotation in degrees (in the sense of [`crate::Transform::similarity`]).
    pub degrees: f64,
    /// Magnification of the frame relative to the reference.
    pub scale: f64,
    /// Height of the correlation peak (0 to 1).
    pub peak: f64,
}

/// The central square of a plane (the spectrum must be isotropic).
fn central_square(plane: &Plane) -> Plane {
    let n = plane.width.min(plane.height);
    let (x0, y0) = ((plane.width - n) / 2, (plane.height - n) / 2);
    let data = (0..n * n)
        .map(|i| plane.data[(y0 + i / n) * plane.width + x0 + i % n])
        .collect();
    Plane::new(n, n, data)
}

/// High-pass filtered, centered magnitude spectrum.
fn spectrum(plane: &Plane) -> Plane {
    let n = plane.width;
    let mut values = windowed(plane);
    fft2(&mut values, n, n, false);
    let half = n / 2;
    let mut out = vec![0.0; n * n];
    for (i, value) in values.iter().enumerate() {
        let (u, v) = ((i % n + half) % n, (i / n + half) % n);
        let (fx, fy) = (
            (u as f32 - half as f32) / n as f32,
            (v as f32 - half as f32) / n as f32,
        );
        let c = (std::f32::consts::PI * fx).cos() * (std::f32::consts::PI * fy).cos();
        out[v * n + u] = value.norm().ln_1p() * (1.0 - c) * (2.0 - c);
    }
    Plane::new(n, n, out)
}

/// Resamples a centered spectrum to log-polar coordinates (x = log radius,
/// y = angle over 180°). The lowest frequencies are left out: they carry the
/// window's own spectrum, which does not scale with the image.
fn log_polar(spectrum: &Plane) -> (Plane, f64) {
    let n = spectrum.width;
    let center = (n / 2) as f64;
    let max_radius = center - 1.0;
    let min_radius = (n as f64 / 32.0).max(3.0);
    let step = (max_radius / min_radius).ln() / (RADII - 1) as f64;
    let mut out = vec![0.0; ANGLES * RADII];
    for a in 0..ANGLES {
        let (sin, cos) = (std::f64::consts::PI * a as f64 / ANGLES as f64).sin_cos();
        for r in 0..RADII {
            let radius = min_radius * (r as f64 * step).exp();
            out[a * RADII + r] = spectrum.sample(center + radius * cos, center + radius * sin);
        }
    }
    // Remove structures that do not move with rotation or scale: anything
    // constant along a radius (the border cross) or around a circle (the
    // window and the high-pass filter).
    for row in out.as_chunks_mut::<RADII>().0 {
        let mean = row.iter().sum::<f32>() / RADII as f32;
        for v in row.iter_mut() {
            *v -= mean;
        }
    }
    for r in 0..RADII {
        let mean = (0..ANGLES).map(|a| out[a * RADII + r]).sum::<f32>() / ANGLES as f32;
        (0..ANGLES).for_each(|a| out[a * RADII + r] -= mean);
    }
    (Plane::new(RADII, ANGLES, out), step)
}

/// Estimates how much `frame` is rotated and scaled relative to `reference`.
/// Works on the central square of both planes.
///
/// # Panics
///
/// If the planes differ in size or are smaller than 16 × 16 pixels.
#[must_use]
pub fn rotation_and_scale(reference: &Plane, frame: &Plane) -> RotationScale {
    assert!(
        (reference.width, reference.height) == (frame.width, frame.height),
        "planes must have the same size"
    );
    assert!(
        reference.width.min(reference.height) >= 16,
        "planes must be at least 16 × 16 pixels"
    );
    let (a, step) = log_polar(&spectrum(&central_square(reference)));
    let (b, _) = log_polar(&spectrum(&central_square(frame)));
    let to_complex = |plane: &Plane| -> Vec<Complex32> {
        let mean = plane.data.iter().sum::<f32>() / plane.data.len() as f32;
        plane
            .data
            .iter()
            .map(|v| Complex32::new(v - mean, 0.0))
            .collect()
    };
    let (mut fa, mut fb) = (to_complex(&a), to_complex(&b));
    fft2(&mut fa, RADII, ANGLES, false);
    fft2(&mut fb, RADII, ANGLES, false);
    let shift = peak(&correlate(&fa, &fb, RADII, ANGLES), RADII, ANGLES);
    RotationScale {
        degrees: shift.dy * 180.0 / ANGLES as f64,
        scale: (-shift.dx * step).exp(),
        peak: shift.peak,
    }
}

#[cfg(test)]
mod tests {
    use stackwerk_lab::warp::{Similarity, warp};
    use stackwerk_lab::{SceneKind, render};

    use super::*;

    fn pair(degrees: f64, scale: f64) -> (Plane, Plane) {
        let truth = render(SceneKind::Hairs, 192, 160, 4).sharp;
        let moved = warp(
            &truth,
            &Similarity {
                rotation_degrees: degrees,
                scale,
                dx: 2.0,
                dy: -1.0,
            },
            &[],
        );
        (Plane::luminance(&truth), Plane::luminance(&moved))
    }

    #[test]
    fn finds_rotation_and_scale_despite_a_shift() {
        for (degrees, scale) in [(3.0, 1.0), (-5.0, 1.0), (0.0, 1.06), (2.0, 0.95)] {
            let (reference, frame) = pair(degrees, scale);
            let estimate = rotation_and_scale(&reference, &frame);
            assert!(
                (estimate.degrees - degrees).abs() < 0.4,
                "{degrees}° → {estimate:?}"
            );
            assert!(
                (estimate.scale - scale).abs() < 0.01,
                "×{scale} → {estimate:?}"
            );
            assert!(estimate.peak > 0.05);
        }
    }

    #[test]
    #[should_panic(expected = "planes must have the same size")]
    fn sizes_must_match() {
        let _ = rotation_and_scale(
            &Plane::new(16, 16, vec![0.0; 256]),
            &Plane::new(16, 17, vec![0.0; 272]),
        );
    }

    #[test]
    #[should_panic(expected = "at least 16")]
    fn tiny_planes_are_refused() {
        let _ = rotation_and_scale(
            &Plane::new(8, 8, vec![0.0; 64]),
            &Plane::new(8, 8, vec![0.0; 64]),
        );
    }
}
