//! Phase correlation: the shift between two images from the phase of their
//! cross-power spectrum (C. D. Kuglin, D. C. Hines, "The phase correlation
//! image alignment method", IEEE Conference on Cybernetics and Society, 1975),
//! with a Hann window against border effects. The sub-pixel position of the
//! peak follows H. Foroosh, J. B. Zerubia, M. Berthod, "Extension of phase
//! correlation to subpixel registration", IEEE TIP 11(3), 2002: the peak is a
//! sampled Dirichlet kernel, so the ratio of the peak and its larger
//! neighbor gives the fractional offset.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex32;

use crate::plane::Plane;

/// In-place 2-D FFT of a row-major `width × height` grid.
pub(crate) fn fft2(data: &mut [Complex32], width: usize, height: usize, inverse: bool) {
    let mut planner = FftPlanner::<f32>::new();
    let (rows, columns) = if inverse {
        (
            planner.plan_fft_inverse(width),
            planner.plan_fft_inverse(height),
        )
    } else {
        (
            planner.plan_fft_forward(width),
            planner.plan_fft_forward(height),
        )
    };
    for row in data.chunks_exact_mut(width) {
        rows.process(row);
    }
    let mut column = vec![Complex32::default(); height];
    for x in 0..width {
        for y in 0..height {
            column[y] = data[y * width + x];
        }
        columns.process(&mut column);
        for y in 0..height {
            data[y * width + x] = column[y];
        }
    }
}

/// The plane minus its mean, times a separable Hann window, as complex values.
pub(crate) fn windowed(plane: &Plane) -> Vec<Complex32> {
    let (w, h) = (plane.width, plane.height);
    let mean = plane.data.iter().sum::<f32>() / plane.data.len() as f32;
    let hann = |i: usize, n: usize| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
    (0..w * h)
        .map(|i| {
            Complex32::new(
                (plane.data[i] - mean) * hann(i % w, w) * hann(i / w, h),
                0.0,
            )
        })
        .collect()
}

/// A shift estimate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shift {
    /// Horizontal shift in pixels.
    pub dx: f64,
    /// Vertical shift in pixels.
    pub dy: f64,
    /// Height of the correlation peak, 0 (no match) to 1 (identical images).
    pub peak: f64,
}

/// Fractional peak offset from the peak and its two neighbors (Foroosh et al.):
/// `δ = c₁ / (c₁ + c₀)` toward the larger neighbor.
fn subpixel(left: f32, center: f32, right: f32) -> f64 {
    let (side, neighbor) = if right >= left {
        (1.0, right)
    } else {
        (-1.0, left)
    };
    let sum = f64::from(neighbor + center);
    if neighbor <= 0.0 || sum <= 1e-12 {
        0.0
    } else {
        side * f64::from(neighbor) / sum
    }
}

/// The correlation surface of two equally sized grids of spectra.
pub(crate) fn correlate(
    reference: &[Complex32],
    frame: &[Complex32],
    width: usize,
    height: usize,
) -> Vec<f32> {
    let mut product: Vec<Complex32> = reference
        .iter()
        .zip(frame)
        .map(|(r, f)| {
            let cross = r.conj() * f;
            let magnitude = cross.norm();
            if magnitude > 1e-12 {
                cross / magnitude
            } else {
                Complex32::default()
            }
        })
        .collect();
    fft2(&mut product, width, height, true);
    let scale = (width * height) as f32;
    product.iter().map(|c| c.re / scale).collect()
}

/// The peak of a correlation surface with sub-pixel position (wrapping, so
/// shifts beyond half the size come out negative).
pub(crate) fn peak(surface: &[f32], width: usize, height: usize) -> Shift {
    let (index, &value) = surface
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .expect("non-empty surface");
    let (px, py) = (index % width, index / width);
    let at = |x: isize, y: isize| {
        surface[(y.rem_euclid(height as isize) as usize) * width
            + x.rem_euclid(width as isize) as usize]
    };
    let (xi, yi) = (px as isize, py as isize);
    let fx = subpixel(at(xi - 1, yi), value, at(xi + 1, yi));
    let fy = subpixel(at(xi, yi - 1), value, at(xi, yi + 1));
    let wrap = |p: usize, n: usize| {
        if p > n / 2 {
            p as f64 - n as f64
        } else {
            p as f64
        }
    };
    Shift {
        dx: wrap(px, width) + fx,
        dy: wrap(py, height) + fy,
        peak: f64::from(value),
    }
}

/// The shift `(dx, dy)` with `frame(p + (dx, dy)) ≈ reference(p)`.
///
/// # Panics
///
/// If the planes differ in size.
#[must_use]
pub fn phase_correlation(reference: &Plane, frame: &Plane) -> Shift {
    assert!(
        (reference.width, reference.height) == (frame.width, frame.height),
        "planes must have the same size"
    );
    let (w, h) = (reference.width, reference.height);
    let mut a = windowed(reference);
    let mut b = windowed(frame);
    fft2(&mut a, w, h, false);
    fft2(&mut b, w, h, false);
    peak(&correlate(&a, &b, w, h), w, h)
}

#[cfg(test)]
mod tests {
    use stackwerk_lab::warp::{Similarity, warp};
    use stackwerk_lab::{SceneKind, render};

    use super::*;

    fn scene_plane(dx: f64, dy: f64) -> Plane {
        let truth = render(SceneKind::Texture, 128, 96, 3).sharp;
        let moved = warp(
            &truth,
            &Similarity {
                dx,
                dy,
                ..Similarity::IDENTITY
            },
            &[],
        );
        Plane::luminance(&moved)
    }

    #[test]
    fn finds_integer_and_subpixel_shifts() {
        let reference = scene_plane(0.0, 0.0);
        for (dx, dy) in [(5.0, -3.0), (0.4, 0.25), (-7.6, 2.3)] {
            let shift = phase_correlation(&reference, &scene_plane(dx, dy));
            assert!((shift.dx - dx).abs() < 0.15, "{dx} → {shift:?}");
            assert!((shift.dy - dy).abs() < 0.15, "{dy} → {shift:?}");
            assert!(shift.peak > 0.1);
        }
    }

    #[test]
    fn identical_images_have_a_strong_peak() {
        let reference = scene_plane(0.0, 0.0);
        let shift = phase_correlation(&reference, &reference);
        assert!(shift.dx.abs() < 1e-3);
        assert!(shift.dy.abs() < 1e-3);
        assert!(shift.peak > 0.9);
    }

    #[test]
    fn flat_images_give_no_peak() {
        let flat = Plane::new(16, 16, vec![0.5; 256]);
        assert!(phase_correlation(&flat, &flat).peak.abs() < 1e-6);
        assert_eq!(subpixel(0.0, 0.0, 0.0), 0.0);
        assert_eq!(subpixel(0.0, -1.0, 0.5), 0.0);
        assert_eq!(subpixel(-0.5, 1.0, -0.2), 0.0);
        assert!((subpixel(0.5, 1.0, 0.0) + 1.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    #[should_panic(expected = "planes must have the same size")]
    fn sizes_must_match() {
        let _ = phase_correlation(
            &Plane::new(2, 2, vec![0.0; 4]),
            &Plane::new(2, 1, vec![0.0; 2]),
        );
    }
}
