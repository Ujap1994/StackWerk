//! Image filters used by the generator and the metrics.

use stackwerk_core::Image;

/// Luminance of linear Rec. 2020 RGB (ITU-R BT.2020 luma coefficients);
/// gray images are returned as they are.
#[must_use]
pub fn luminance(image: &Image) -> Vec<f32> {
    if image.channels() < 3 {
        return image.plane(0).to_vec();
    }
    let (r, g, b) = (image.plane(0), image.plane(1), image.plane(2));
    (0..image.pixel_count())
        .map(|i| 0.2627 * r[i] + 0.6780 * g[i] + 0.0593 * b[i])
        .collect()
}

/// A normalized 1-D Gaussian kernel of `radius` taps on each side.
fn kernel(sigma: f32, radius: usize) -> Vec<f32> {
    let weights: Vec<f32> = (0..=2 * radius)
        .map(|i| {
            let x = i as f32 - radius as f32;
            (-x * x / (2.0 * sigma * sigma)).exp()
        })
        .collect();
    let sum: f32 = weights.iter().sum();
    weights.into_iter().map(|w| w / sum).collect()
}

/// Separable Gaussian blur of one plane with clamp-to-edge borders. The
/// kernel reaches `radius` pixels (default three standard deviations).
#[must_use]
pub fn gaussian_blur(
    plane: &[f32],
    width: usize,
    height: usize,
    sigma: f32,
    radius: Option<usize>,
) -> Vec<f32> {
    if sigma < 0.05 {
        return plane.to_vec();
    }
    let radius = radius
        .unwrap_or_else(|| (3.0 * sigma).ceil() as usize)
        .max(1);
    let weights = kernel(sigma, radius);
    let clamp = |value: isize, size: usize| value.clamp(0, size as isize - 1) as usize;
    let mut horizontal = vec![0.0; plane.len()];
    for y in 0..height {
        let row = &plane[y * width..(y + 1) * width];
        for x in 0..width {
            horizontal[y * width + x] = weights
                .iter()
                .enumerate()
                .map(|(i, w)| w * row[clamp(x as isize + i as isize - radius as isize, width)])
                .sum();
        }
    }
    let mut out = vec![0.0; plane.len()];
    for y in 0..height {
        for x in 0..width {
            out[y * width + x] = weights
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    w * horizontal
                        [clamp(y as isize + i as isize - radius as isize, height) * width + x]
                })
                .sum();
        }
    }
    out
}

/// Halves an image by averaging 2 × 2 blocks (odd edges repeat).
#[must_use]
pub fn downsample(plane: &[f32], width: usize, height: usize) -> (Vec<f32>, usize, usize) {
    let (w, h) = (width.div_ceil(2), height.div_ceil(2));
    let at = |x: usize, y: usize| plane[y.min(height - 1) * width + x.min(width - 1)];
    let out = (0..w * h)
        .map(|i| {
            let (x, y) = (2 * (i % w), 2 * (i / w));
            (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0
        })
        .collect();
    (out, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_preserves_energy_and_symmetry() {
        let mut impulse = vec![0.0; 21 * 21];
        impulse[10 * 21 + 10] = 1.0;
        let blurred = gaussian_blur(&impulse, 21, 21, 1.5, None);
        assert!((blurred.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        assert!((blurred[10 * 21 + 8] - blurred[10 * 21 + 12]).abs() < 1e-7);
        assert!((blurred[8 * 21 + 10] - blurred[10 * 21 + 8]).abs() < 1e-7);
        assert!(blurred[10 * 21 + 10] < 0.1);
        assert_eq!(gaussian_blur(&impulse, 21, 21, 0.0, None), impulse);
        let wide = gaussian_blur(&impulse, 21, 21, 1.5, Some(5));
        assert!((wide.iter().sum::<f32>() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn blur_keeps_constants_at_the_border() {
        let flat = vec![0.3; 5 * 4];
        assert!(
            gaussian_blur(&flat, 5, 4, 2.0, None)
                .iter()
                .all(|v| (v - 0.3).abs() < 1e-6)
        );
    }

    #[test]
    fn luminance_and_downsampling() {
        let white = Image::from_planes(1, 1, vec![vec![1.0]; 3]).unwrap();
        assert!((luminance(&white)[0] - 1.0).abs() < 1e-6);
        let gray = Image::from_planes(1, 1, vec![vec![0.4]]).unwrap();
        assert_eq!(luminance(&gray), vec![0.4]);
        let (small, w, h) = downsample(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 3, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(small, vec![3.0, 4.5]);
    }
}
