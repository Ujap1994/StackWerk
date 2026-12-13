//! Focus measures: how sharp each pixel of a frame is. Every measure is a
//! local contrast of the luminance, averaged over a window:
//!
//! * modified Laplacian and its energy, the sum-modified Laplacian
//!   (S. K. Nayar, Y. Nakagawa, "Shape from focus", IEEE PAMI 16(8), 1994);
//! * Tenengrad, the Sobel gradient energy (E. Krotkov, "Focusing", IJCV 1(3),
//!   1987);
//! * local variance;
//! * energy of the Laplacian of Gaussian.
//!
//! The noise-aware variant subtracts what the measure answers to pure noise
//! of the frame's level, estimated with the mask of J. Immerkær, "Fast noise
//! variance estimation", CVIU 64(2), 1996, and a median (D. L. Donoho,
//! I. M. Johnstone, "Ideal spatial adaptation by wavelet shrinkage",
//! Biometrika 81(3), 1994), so blurred frames do not win with their noise. Clipped highlights carry no focus information and score zero.

use rayon::prelude::*;
use stackwerk_align::Plane;

use crate::filters::{box_blur, box_blur_owned, gaussian_blur};

/// Luminance at or above this is treated as clipped.
pub const CLIPPED: f32 = 0.95;

/// A focus measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusMeasure {
    /// Mean absolute modified Laplacian.
    ModifiedLaplacian,
    /// Mean squared modified Laplacian.
    SumModifiedLaplacian,
    /// Mean Sobel gradient energy.
    Tenengrad,
    /// Local variance.
    Variance,
    /// Mean squared Laplacian of Gaussian (σ = 1).
    LaplacianOfGaussian,
}

impl FocusMeasure {
    /// Every measure, for benchmarks.
    pub const ALL: [Self; 5] = [
        Self::ModifiedLaplacian,
        Self::SumModifiedLaplacian,
        Self::Tenengrad,
        Self::Variance,
        Self::LaplacianOfGaussian,
    ];
}

/// How focus is measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusOptions {
    /// The measure.
    pub measure: FocusMeasure,
    /// Radius of the averaging window in pixels.
    pub radius: usize,
    /// Subtract the frame's noise response.
    pub noise_aware: bool,
}

impl Default for FocusOptions {
    /// The defaults chosen on the synthetic suite (see `tests/focus_selection.rs`).
    fn default() -> Self {
        Self {
            measure: FocusMeasure::LaplacianOfGaussian,
            radius: 3,
            noise_aware: true,
        }
    }
}

/// The pointwise measure before averaging.
fn pointwise(data: &[f32], w: usize, h: usize, measure: FocusMeasure) -> Vec<f32> {
    let blurred;
    let d: &[f32] = if measure == FocusMeasure::LaplacianOfGaussian {
        blurred = gaussian_blur(data, w, h, 1.0);
        &blurred
    } else {
        data
    };
    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, line)| {
        // The rows above, at and below `y` (clamped), so that each tap only
        // clamps its column.
        let rows: [&[f32]; 3] = std::array::from_fn(|k| {
            let r = (y + k).saturating_sub(1).min(h - 1);
            &d[r * w..(r + 1) * w]
        });
        let last = w as isize - 1;
        for (x, value) in line.iter_mut().enumerate() {
            let x = x as isize;
            let p =
                |dx: isize, dy: isize| rows[(dy + 1) as usize][(x + dx).clamp(0, last) as usize];
            let c = p(0, 0);
            *value = match measure {
                FocusMeasure::ModifiedLaplacian => {
                    (2.0 * c - p(-1, 0) - p(1, 0)).abs() + (2.0 * c - p(0, -1) - p(0, 1)).abs()
                }
                FocusMeasure::SumModifiedLaplacian => ((2.0 * c - p(-1, 0) - p(1, 0)).abs()
                    + (2.0 * c - p(0, -1) - p(0, 1)).abs())
                .powi(2),
                FocusMeasure::Tenengrad => {
                    let gx =
                        p(1, -1) + 2.0 * p(1, 0) + p(1, 1) - p(-1, -1) - 2.0 * p(-1, 0) - p(-1, 1);
                    let gy =
                        p(-1, 1) + 2.0 * p(0, 1) + p(1, 1) - p(-1, -1) - 2.0 * p(0, -1) - p(1, -1);
                    gx * gx + gy * gy
                }
                FocusMeasure::Variance => c * c,
                FocusMeasure::LaplacianOfGaussian => {
                    (4.0 * c - p(-1, 0) - p(1, 0) - p(0, -1) - p(0, 1)).powi(2)
                }
            };
        }
    });
    out
}

/// The measure averaged over the window (unclipped, without noise handling).
fn raw(data: &[f32], w: usize, h: usize, options: &FocusOptions) -> Vec<f32> {
    let mut map = box_blur_owned(pointwise(data, w, h, options.measure), w, h, options.radius);
    if options.measure == FocusMeasure::Variance {
        let mean = box_blur(data, w, h, options.radius);
        for (value, m) in map.iter_mut().zip(mean) {
            *value = (*value - m * m).max(0.0);
        }
    }
    map
}

/// The bin holding the item of rank `rank` (counting from 0) in sorted
/// order, and its rank within that bin.
fn locate(counts: &[u64], rank: u64) -> (usize, u64) {
    let mut below = 0;
    let bin = counts
        .iter()
        .position(|&count| {
            below += count;
            rank < below
        })
        .unwrap_or(counts.len() - 1);
    (bin, rank + counts[bin] - below)
}

/// The value of rank `rank` (from 0, in ascending order) among the
/// non-negative values that `row(y)` yields for the rows `0..rows`, without
/// a copy of them: the bit patterns of non-negative floats sort like their
/// values, so a histogram of the upper 16 bits finds the bin of the value
/// and a second one of the lower 16 bits within that bin its exact bits.
pub(crate) fn select_rank<I: Iterator<Item = f32>>(
    rows: usize,
    row: impl Fn(usize) -> I + Sync,
    rank: u64,
) -> f32 {
    let histogram = |bin: &(dyn Fn(u32) -> Option<usize> + Sync)| {
        (0..rows)
            .into_par_iter()
            .with_min_len(16)
            .fold(
                || vec![0u64; 1 << 16],
                |mut counts, y| {
                    for value in row(y) {
                        if let Some(index) = bin(value.to_bits()) {
                            counts[index] += 1;
                        }
                    }
                    counts
                },
            )
            .reduce(
                || vec![0u64; 1 << 16],
                |mut sum, counts| {
                    for (total, count) in sum.iter_mut().zip(counts) {
                        *total += count;
                    }
                    sum
                },
            )
    };
    let (upper, rest) = locate(&histogram(&|bits| Some((bits >> 16) as usize)), rank);
    let (lower, _) = locate(
        &histogram(&|bits| ((bits >> 16) as usize == upper).then_some((bits & 0xFFFF) as usize)),
        rest,
    );
    f32::from_bits(((upper as u32) << 16) | lower as u32)
}

/// Standard deviation of the noise of a plane: Immerkær's mask (which
/// cancels smooth structure) with the median absolute response, so edges
/// do not count as noise as long as they cover less than half the plane.
#[must_use]
pub fn noise_level(data: &[f32], w: usize, h: usize) -> f32 {
    if w < 3 || h < 3 {
        return 0.0;
    }
    // Immerkær's response at the inner pixels of row `y`.
    let responses = |y: usize| {
        let (a, b, c) = (
            &data[(y - 1) * w..y * w],
            &data[y * w..(y + 1) * w],
            &data[(y + 1) * w..(y + 2) * w],
        );
        (1..w - 1).map(move |x| {
            (a[x - 1] - 2.0 * a[x] + a[x + 1] - 2.0 * b[x - 1] + 4.0 * b[x] - 2.0 * b[x + 1]
                + c[x - 1]
                - 2.0 * c[x]
                + c[x + 1])
                .abs()
        })
    };
    let middle = ((w - 2) * (h - 2) / 2) as u64;
    let median = select_rank(h - 2, |y| responses(y + 1), middle);
    median / (6.0 * 0.6745)
}

/// Deterministic unit-variance noise (sum of four hashed uniforms).
pub(crate) fn unit_noise(size: usize) -> Vec<f32> {
    (0..size * size)
        .map(|i| {
            let mut state = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66;
            let mut sum = 0.0f32;
            for _ in 0..4 {
                state ^= state >> 31;
                state = state.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                state ^= state >> 27;
                sum += (state >> 40) as f32 / (1u64 << 24) as f32 - 0.5;
            }
            sum * 3.0f32.sqrt()
        })
        .collect()
}

/// What the measure answers to noise of standard deviation `sigma`.
fn noise_response(sigma: f32, options: &FocusOptions) -> f32 {
    const SIZE: usize = 64;
    let noise: Vec<f32> = unit_noise(SIZE).iter().map(|v| v * sigma).collect();
    let mut map = raw(&noise, SIZE, SIZE, options);
    let middle = map.len() / 2;
    *map.select_nth_unstable_by(middle, f32::total_cmp).1
}

/// The focus map of a luminance plane.
#[must_use]
pub fn focus_map(luminance: &Plane, options: &FocusOptions) -> Vec<f32> {
    let (w, h, data) = (luminance.width, luminance.height, &luminance.data);
    // The median response to the frame's own noise level (measured first, so
    // that its buffers are gone before the map is made).
    let floor = if options.noise_aware {
        noise_response(noise_level(data, w, h), options)
    } else {
        0.0
    };
    let mut map = raw(data, w, h, options);
    // Clipped pixels and their neighbors score zero.
    map.par_chunks_mut(w).enumerate().for_each_init(
        || vec![false; w],
        |column, (y, row)| {
            let rows = y.saturating_sub(1)..(y + 2).min(h);
            for (x, near) in column.iter_mut().enumerate() {
                *near = rows.clone().any(|r| data[r * w + x] >= CLIPPED);
            }
            for (x, value) in row.iter_mut().enumerate() {
                *value = if column[x.saturating_sub(1)..(x + 2).min(w)].contains(&true) {
                    0.0
                } else {
                    (*value - floor).max(0.0)
                };
            }
        },
    );
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker(contrast: f32, blur: f32) -> Plane {
        let data: Vec<f32> = (0..32 * 32)
            .map(|i| 0.4 + contrast * ((i % 32 / 8 + i / 32 / 8) % 2) as f32)
            .collect();
        Plane::new(32, 32, gaussian_blur(&data, 32, 32, blur))
    }

    #[test]
    fn every_measure_prefers_the_sharp_frame() {
        for measure in FocusMeasure::ALL {
            for noise_aware in [false, true] {
                let options = FocusOptions {
                    measure,
                    radius: 2,
                    noise_aware,
                };
                let sharp = focus_map(&checker(0.2, 0.0), &options);
                let soft = focus_map(&checker(0.2, 1.5), &options);
                // On the edge between two cells.
                assert!(
                    sharp[12 * 32 + 16] > soft[12 * 32 + 16],
                    "{measure:?} {noise_aware}"
                );
            }
        }
    }

    #[test]
    fn noise_is_estimated_and_removed() {
        let noisy: Vec<f32> = unit_noise(64).iter().map(|v| 0.3 + 0.01 * v).collect();
        let sigma = noise_level(&noisy, 64, 64);
        assert!((sigma - 0.01).abs() < 0.002, "{sigma}");
        assert_eq!(noise_level(&[0.0; 4], 2, 2), 0.0);
        assert_eq!(noise_level(&[0.0; 6], 3, 2), 0.0);
        let plane = Plane::new(64, 64, noisy);
        let options = FocusOptions::default();
        let map = focus_map(&plane, &options);
        let zero = map.iter().filter(|&&v| v == 0.0).count();
        assert!(zero > map.len() / 3, "{zero}");
        assert!(
            focus_map(
                &plane,
                &FocusOptions {
                    noise_aware: false,
                    ..options
                }
            )
            .iter()
            .all(|&v| v > 0.0)
        );
    }

    #[test]
    fn clipped_highlights_carry_no_focus() {
        let mut plane = checker(0.2, 0.0);
        for value in &mut plane.data[..64] {
            *value = 1.0;
        }
        let map = focus_map(
            &plane,
            &FocusOptions {
                noise_aware: false,
                ..FocusOptions::default()
            },
        );
        assert_eq!(map[32], 0.0);
        assert!(map[12 * 32 + 16] > 0.0);
    }
}
