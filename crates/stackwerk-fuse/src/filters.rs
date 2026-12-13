//! Fast separable filters on row-major planes: box blurs by running sums and
//! Gaussian blurs approximated by three successive box blurs (W. M. Wells,
//! "Efficient synthesis of Gaussian filters by cascaded uniform filters",
//! IEEE PAMI 8(2), 1986), with two box widths chosen so the variance matches
//! exactly (P. Kovesi, "Fast almost-Gaussian filtering", DICTA 2010). Rows
//! are processed in parallel.

use rayon::prelude::*;

/// Rows per band of the vertical pass.
const BAND: usize = 64;

/// Horizontal box blur of every row in place (window clamped to the row),
/// from prefix sums in f64.
fn box_rows(data: &mut [f32], width: usize, radius: usize) {
    data.par_chunks_mut(width).for_each_init(
        || vec![0.0f64; width + 1],
        |prefix, row| {
            for (x, value) in row.iter().enumerate() {
                prefix[x + 1] = prefix[x] + f64::from(*value);
            }
            for (x, value) in row.iter_mut().enumerate() {
                let (a, b) = (x.saturating_sub(radius), (x + radius + 1).min(width));
                *value = ((prefix[b] - prefix[a]) / (b - a) as f64) as f32;
            }
        },
    );
}

/// Vertical box blur (window clamped to the column). Bands of rows run in
/// parallel; within a band, two running column sums in f64 give the window
/// of each row, so the rows are read in order and no transpose is needed.
fn box_columns(data: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; data.len()];
    let add = |sums: &mut [f64], y: usize| {
        for (sum, value) in sums.iter_mut().zip(&data[y * width..(y + 1) * width]) {
            *sum += f64::from(*value);
        }
    };
    out.par_chunks_mut(BAND * width)
        .enumerate()
        .for_each(|(band, target)| {
            let first = band * BAND;
            // `below` sums the rows from `start` up to the window, `upto`
            // up to its end; their difference is the window.
            let start = first.saturating_sub(radius);
            let (mut below, mut upto) = (vec![0.0f64; width], vec![0.0f64; width]);
            let (mut a, mut b) = (start, start);
            for (i, line) in target.chunks_exact_mut(width).enumerate() {
                let y = first + i;
                while b < (y + radius + 1).min(height) {
                    add(&mut upto, b);
                    b += 1;
                }
                while a < y.saturating_sub(radius) {
                    add(&mut below, a);
                    a += 1;
                }
                let count = (b - a) as f64;
                for ((value, high), low) in line.iter_mut().zip(&upto).zip(&below) {
                    *value = ((high - low) / count) as f32;
                }
            }
        });
    out
}

/// Box blur of a plane the caller gives up: the rows are blurred in place,
/// the columns into one new plane.
pub(crate) fn box_blur_owned(
    mut data: Vec<f32>,
    width: usize,
    height: usize,
    radius: usize,
) -> Vec<f32> {
    if radius == 0 || data.is_empty() {
        return data;
    }
    box_rows(&mut data, width, radius);
    box_columns(&data, width, height, radius)
}

/// Box blur with a square window of `2 · radius + 1` pixels, clamped at the
/// borders (the mean of the pixels inside the image).
#[must_use]
pub fn box_blur(data: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    box_blur_owned(data.to_vec(), width, height, radius)
}

/// Radii of the three box passes whose combined variance is `sigma²`.
fn box_radii(sigma: f32) -> [usize; 3] {
    let variance = 12.0 * f64::from(sigma) * f64::from(sigma);
    let ideal = (variance / 3.0 + 1.0).sqrt();
    let mut lower = ideal.floor() as usize;
    if lower.is_multiple_of(2) {
        lower = lower.saturating_sub(1).max(1);
    }
    let l = lower as f64;
    let passes = ((variance - 3.0 * l * l - 12.0 * l - 9.0) / (-4.0 * l - 4.0))
        .round()
        .clamp(0.0, 3.0) as usize;
    let mut radii = [lower.div_ceil(2); 3];
    for radius in radii.iter_mut().take(passes) {
        *radius = (lower - 1) / 2;
    }
    radii
}

/// Gaussian blur with standard deviation `sigma` (three box blurs whose
/// combined variance matches to within half a step of the box widths, about
/// σ / 3: plenty for weights and focus maps).
#[must_use]
pub fn gaussian_blur(data: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f32> {
    gaussian_blur_owned(data.to_vec(), width, height, sigma)
}

/// [`gaussian_blur`] of a plane the caller gives up (no copy of it).
pub(crate) fn gaussian_blur_owned(
    data: Vec<f32>,
    width: usize,
    height: usize,
    sigma: f32,
) -> Vec<f32> {
    box_radii(sigma).into_iter().fold(data, |out, radius| {
        box_blur_owned(out, width, height, radius)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_blur_averages_clipped_windows() {
        let data: Vec<f32> = (0..12).map(|i| i as f32).collect();
        let blurred = box_blur(&data, 4, 3, 1);
        assert!((blurred[5] - 5.0).abs() < 1e-6);
        assert!((blurred[0] - 2.5).abs() < 1e-6);
        assert_eq!(box_blur(&data, 4, 3, 0), data);
        assert_eq!(box_blur(&[], 0, 0, 2), Vec::<f32>::new());
    }

    #[test]
    fn box_blur_matches_the_window_mean_across_bands() {
        // Taller than a band, with radii up to beyond the image.
        let (w, h) = (7, 3 * BAND + 5);
        let data: Vec<f32> = (0..w * h)
            .map(|i| ((i * 7919) % 113) as f32 / 17.0)
            .collect();
        for radius in [1, 2, 9, BAND + 3, 2 * h] {
            let blurred = box_blur(&data, w, h, radius);
            for y in 0..h {
                for x in 0..w {
                    let (ys, ye) = (y.saturating_sub(radius), (y + radius + 1).min(h));
                    let (xs, xe) = (x.saturating_sub(radius), (x + radius + 1).min(w));
                    let mut sum = 0.0f64;
                    for yy in ys..ye {
                        for xx in xs..xe {
                            sum += f64::from(data[yy * w + xx]);
                        }
                    }
                    let mean = sum / ((ye - ys) * (xe - xs)) as f64;
                    let value = f64::from(blurred[y * w + x]);
                    assert!(
                        (value - mean).abs() < 1e-5,
                        "{radius} ({x}, {y}): {value} {mean}"
                    );
                }
            }
        }
    }

    #[test]
    fn box_radii_match_the_variance() {
        for sigma in [0.5f32, 1.0, 2.0, 3.3, 8.0] {
            let variance: f64 = box_radii(sigma)
                .iter()
                .map(|&r| ((2 * r + 1).pow(2) - 1) as f64 / 12.0)
                .sum();
            // Swapping one box width changes the variance by a step; the match
            // is within half a step, about σ / 3.
            assert!(
                (variance - f64::from(sigma * sigma)).abs() <= f64::from(sigma) / 3.0 + 0.1,
                "{sigma}: {variance}"
            );
        }
        assert_eq!(box_radii(0.0), [0, 0, 0]);
    }

    #[test]
    fn gaussian_blur_keeps_the_mean_and_spreads_impulses() {
        let mut impulse = vec![0.0f32; 41 * 41];
        impulse[20 * 41 + 20] = 1.0;
        let blurred = gaussian_blur(&impulse, 41, 41, 3.0);
        assert!((blurred.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        // Variance along x close to σ² = 9.
        let variance: f32 = blurred
            .iter()
            .enumerate()
            .map(|(i, v)| v * ((i % 41) as f32 - 20.0).powi(2))
            .sum();
        // Box widths come in steps, so the variance is matched to about σ / 3.
        assert!((variance - 9.0).abs() < 1.1, "{variance}");
        assert_eq!(gaussian_blur(&impulse, 41, 41, 0.0), impulse);
    }
}
