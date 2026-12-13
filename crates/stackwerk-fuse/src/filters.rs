//! Fast separable filters on row-major planes: box blurs by running sums and
//! Gaussian blurs approximated by three successive box blurs (W. M. Wells,
//! "Efficient synthesis of Gaussian filters by cascaded uniform filters",
//! IEEE PAMI 8(2), 1986), with two box widths chosen so the variance matches
//! exactly (P. Kovesi, "Fast almost-Gaussian filtering", DICTA 2010). Rows
//! are processed in parallel.

use rayon::prelude::*;

/// Mean over each row's window `[x − r, x + r]`, clipped at the border.
fn box_rows(data: &[f32], width: usize, radius: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; data.len()];
    out.par_chunks_mut(width)
        .zip(data.par_chunks(width))
        .for_each(|(target, row)| {
            let mut prefix = vec![0.0f64; width + 1];
            for (x, value) in row.iter().enumerate() {
                prefix[x + 1] = prefix[x] + f64::from(*value);
            }
            for (x, value) in target.iter_mut().enumerate() {
                let (a, b) = (x.saturating_sub(radius), (x + radius + 1).min(width));
                *value = ((prefix[b] - prefix[a]) / (b - a) as f64) as f32;
            }
        });
    out
}

/// The transposed `width × height` plane.
fn transpose(data: &[f32], width: usize, height: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; data.len()];
    out.par_chunks_mut(height)
        .enumerate()
        .for_each(|(x, column)| {
            for (y, value) in column.iter_mut().enumerate() {
                *value = data[y * width + x];
            }
        });
    out
}

/// Mean over a `(2r + 1)²` window, clipped at the border.
#[must_use]
pub fn box_blur(data: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || data.is_empty() {
        return data.to_vec();
    }
    let rows = box_rows(data, width, radius);
    let columns = box_rows(&transpose(&rows, width, height), height, radius);
    transpose(&columns, height, width)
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
    let mut out = data.to_vec();
    for radius in box_radii(sigma) {
        out = box_blur(&out, width, height, radius);
    }
    out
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
