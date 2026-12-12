//! Image-quality metrics against ground truth.

use stackwerk_color::{delta_e_2000, working_to_lab};
use stackwerk_core::Image;

use crate::filter::{downsample, gaussian_blur, luminance};
use crate::warp::{Similarity, corner_error};

fn assert_same_size(a: &Image, b: &Image) {
    assert!(
        a.width() == b.width() && a.height() == b.height() && a.channels() == b.channels(),
        "images must have the same size and channels"
    );
}

/// Peak signal-to-noise ratio in dB (peak 1.0, all channels). Identical
/// images give infinity.
///
/// # Panics
///
/// If the images differ in size or channels.
#[must_use]
pub fn psnr(result: &Image, truth: &Image) -> f64 {
    assert_same_size(result, truth);
    let count = (result.pixel_count() * result.channels()) as f64;
    let mse = result
        .planes()
        .iter()
        .zip(truth.planes())
        .flat_map(|(a, b)| a.iter().zip(b).map(|(x, y)| f64::from(x - y).powi(2)))
        .sum::<f64>()
        / count;
    if mse == 0.0 {
        f64::INFINITY
    } else {
        -10.0 * mse.log10()
    }
}

const C1: f32 = 0.01 * 0.01;
const C2: f32 = 0.03 * 0.03;

/// Mean SSIM and mean contrast-structure term of one plane (11 × 11
/// Gaussian window, σ = 1.5, dynamic range 1).
fn ssim_terms(a: &[f32], b: &[f32], width: usize, height: usize) -> (f64, f64) {
    let blur = |values: &[f32]| gaussian_blur(values, width, height, 1.5, Some(5));
    let product = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).collect::<Vec<f32>>();
    let (mu_a, mu_b) = (blur(a), blur(b));
    let (aa, bb, ab) = (
        blur(&product(a, a)),
        blur(&product(b, b)),
        blur(&product(a, b)),
    );
    let (mut ssim, mut cs) = (0.0, 0.0);
    for i in 0..a.len() {
        let var_a = aa[i] - mu_a[i] * mu_a[i];
        let var_b = bb[i] - mu_b[i] * mu_b[i];
        let cov = ab[i] - mu_a[i] * mu_b[i];
        let contrast = (2.0 * cov + C2) / (var_a + var_b + C2);
        let luminance =
            (2.0 * mu_a[i] * mu_b[i] + C1) / (mu_a[i] * mu_a[i] + mu_b[i] * mu_b[i] + C1);
        ssim += f64::from(luminance * contrast);
        cs += f64::from(contrast);
    }
    (ssim / a.len() as f64, cs / a.len() as f64)
}

/// Structural similarity (Z. Wang, A. C. Bovik, H. R. Sheikh, E. P.
/// Simoncelli, "Image quality assessment: from error visibility to structural
/// similarity", IEEE TIP 13(4), 2004), averaged over channels.
///
/// # Panics
///
/// If the images differ in size or channels.
#[must_use]
pub fn ssim(result: &Image, truth: &Image) -> f64 {
    assert_same_size(result, truth);
    let total: f64 = (0..result.channels())
        .map(|c| {
            ssim_terms(
                result.plane(c),
                truth.plane(c),
                result.width(),
                result.height(),
            )
            .0
        })
        .sum();
    total / result.channels() as f64
}

/// Weights of the five MS-SSIM scales (Wang, Simoncelli, Bovik 2003).
const MS_WEIGHTS: [f64; 5] = [0.0448, 0.2856, 0.3001, 0.2363, 0.1333];

/// Multi-scale SSIM on luminance (Z. Wang, E. P. Simoncelli, A. C. Bovik,
/// "Multiscale structural similarity for image quality assessment",
/// Asilomar 2003). Uses as many of the five scales as the image size allows
/// (at least 11 pixels per side) and renormalizes the weights.
///
/// # Panics
///
/// If the images differ in size or channels.
#[must_use]
pub fn ms_ssim(result: &Image, truth: &Image) -> f64 {
    assert_same_size(result, truth);
    let (mut a, mut b) = (luminance(result), luminance(truth));
    let (mut w, mut h) = (result.width(), result.height());
    let mut scales = Vec::new();
    for scale in 0..MS_WEIGHTS.len() {
        let (ssim_value, cs) = ssim_terms(&a, &b, w, h);
        scales.push((scale, ssim_value, cs));
        if w.min(h) < 22 {
            break;
        }
        (a, _, _) = downsample(&a, w, h);
        (b, w, h) = downsample(&b, w, h);
    }
    let weights: f64 = scales.iter().map(|(s, _, _)| MS_WEIGHTS[*s]).sum();
    let last = scales.len() - 1;
    scales
        .iter()
        .map(|&(s, ssim_value, cs)| {
            let term = if s == last { ssim_value } else { cs };
            term.max(1e-6).powf(MS_WEIGHTS[s] / weights)
        })
        .product()
}

/// Mean CIEDE2000 color difference between two working-space RGB images.
///
/// # Panics
///
/// If the images differ in size or are not RGB.
#[must_use]
pub fn mean_delta_e(result: &Image, truth: &Image) -> f64 {
    assert_same_size(result, truth);
    let a = working_to_lab(result).expect("RGB image");
    let b = working_to_lab(truth).expect("RGB image");
    a.iter()
        .zip(&b)
        .map(|(x, y)| delta_e_2000(*x, *y))
        .sum::<f64>()
        / a.len() as f64
}

/// Errors near depth discontinuities compared with errors elsewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HaloReport {
    /// Mean absolute luminance error within the band around depth edges.
    pub band_error: f64,
    /// Mean absolute luminance error outside the band.
    pub elsewhere_error: f64,
    /// Number of pixels in the band.
    pub band_pixels: usize,
}

/// The halo metric (own design): fusion methods tend to produce bright or
/// dark fringes along depth discontinuities. The band contains every pixel
/// within `radius` pixels of a depth step larger than `threshold`; the
/// report compares the luminance error inside and outside it.
///
/// # Panics
///
/// If the images differ in size or `depth` has the wrong length.
#[must_use]
pub fn halo(
    result: &Image,
    truth: &Image,
    depth: &[f32],
    radius: usize,
    threshold: f32,
) -> HaloReport {
    assert_same_size(result, truth);
    let (w, h) = (result.width(), result.height());
    assert_eq!(depth.len(), w * h, "depth map size");
    let mut edge = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let d = depth[y * w + x];
            let right = x + 1 < w && (depth[y * w + x + 1] - d).abs() > threshold;
            let down = y + 1 < h && (depth[(y + 1) * w + x] - d).abs() > threshold;
            edge[y * w + x] = right || down;
        }
    }
    let mut band = vec![false; w * h];
    for (i, _) in edge.iter().enumerate().filter(|(_, e)| **e) {
        let (x, y) = (i % w, i / w);
        for yy in y.saturating_sub(radius)..=(y + radius).min(h - 1) {
            for xx in x.saturating_sub(radius)..=(x + radius).min(w - 1) {
                band[yy * w + xx] = true;
            }
        }
    }
    let (ya, yb) = (luminance(result), luminance(truth));
    let (mut inside, mut outside, mut n_in, mut n_out) = (0.0, 0.0, 0usize, 0usize);
    for i in 0..w * h {
        let error = f64::from((ya[i] - yb[i]).abs());
        if band[i] {
            inside += error;
            n_in += 1;
        } else {
            outside += error;
            n_out += 1;
        }
    }
    let mean = |sum: f64, n: usize| if n == 0 { 0.0 } else { sum / n as f64 };
    HaloReport {
        band_error: mean(inside, n_in),
        elsewhere_error: mean(outside, n_out),
        band_pixels: n_in,
    }
}

/// Acutance: the mean luminance gradient magnitude (Sobel). Higher is sharper.
#[must_use]
pub fn acutance(image: &Image) -> f64 {
    let y = luminance(image);
    let (w, h) = (image.width(), image.height());
    if w < 3 || h < 3 {
        return 0.0;
    }
    let at = |x: usize, yy: usize| y[yy * w + x];
    let mut sum = 0.0;
    for yy in 1..h - 1 {
        for x in 1..w - 1 {
            let gx = at(x + 1, yy - 1) + 2.0 * at(x + 1, yy) + at(x + 1, yy + 1)
                - at(x - 1, yy - 1)
                - 2.0 * at(x - 1, yy)
                - at(x - 1, yy + 1);
            let gy = at(x - 1, yy + 1) + 2.0 * at(x, yy + 1) + at(x + 1, yy + 1)
                - at(x - 1, yy - 1)
                - 2.0 * at(x, yy - 1)
                - at(x + 1, yy - 1);
            sum += f64::from(gx.hypot(gy));
        }
    }
    sum / ((w - 2) * (h - 2)) as f64
}

/// How far an estimated transform is from the true one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegistrationError {
    /// Largest displacement of an image corner in pixels.
    pub corner_pixels: f64,
    /// Rotation difference in degrees.
    pub rotation_degrees: f64,
    /// Scale difference in percent.
    pub scale_percent: f64,
}

/// Compares an estimated frame transform with the truth.
#[must_use]
pub fn registration_error(
    estimated: &Similarity,
    truth: &Similarity,
    width: usize,
    height: usize,
) -> RegistrationError {
    RegistrationError {
        corner_pixels: corner_error(estimated, truth, width, height),
        rotation_degrees: (estimated.rotation_degrees - truth.rotation_degrees).abs(),
        scale_percent: 100.0 * (estimated.scale / truth.scale - 1.0).abs(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::scene::{SceneKind, render};

    fn noisy(image: &Image, sigma: f64, seed: u64) -> Image {
        let mut rng = Rng::new(seed);
        let mut out = image.clone();
        for c in 0..out.channels() {
            out.plane_mut(c)
                .iter_mut()
                .for_each(|v| *v += (sigma * rng.normal()) as f32);
        }
        out
    }

    fn blurred(image: &Image, sigma: f32) -> Image {
        let planes = image
            .planes()
            .iter()
            .map(|p| gaussian_blur(p, image.width(), image.height(), sigma, None))
            .collect();
        Image::from_planes(image.width(), image.height(), planes).unwrap()
    }

    #[test]
    fn psnr_values() {
        let truth = render(SceneKind::Gradient, 16, 16, 0).sharp;
        assert_eq!(psnr(&truth, &truth), f64::INFINITY);
        let mut shifted = truth.clone();
        for c in 0..3 {
            shifted.plane_mut(c).iter_mut().for_each(|v| *v += 0.01);
        }
        assert!((psnr(&shifted, &truth) - 40.0).abs() < 0.01);
    }

    #[test]
    fn ssim_ranks_distortions() {
        let truth = render(SceneKind::Texture, 64, 48, 1).sharp;
        assert!((ssim(&truth, &truth) - 1.0).abs() < 1e-9);
        let light = ssim(&noisy(&truth, 0.01, 1), &truth);
        let heavy = ssim(&noisy(&truth, 0.08, 2), &truth);
        assert!(light > heavy, "{light} {heavy}");
        assert!(light < 1.0, "{light}");
        assert!(ssim(&blurred(&truth, 2.0), &truth) < 0.9);
    }

    #[test]
    fn ms_ssim_ranks_distortions_at_every_size() {
        let large = render(SceneKind::Hairs, 192, 192, 2).sharp;
        assert!((ms_ssim(&large, &large) - 1.0).abs() < 1e-9);
        let worse = ms_ssim(&blurred(&large, 1.5), &large);
        assert!((0.3..0.99).contains(&worse), "{worse}");
        let small = render(SceneKind::Hairs, 16, 16, 2).sharp;
        assert!((ms_ssim(&small, &small) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn delta_e_measures_color_shifts() {
        let truth = render(SceneKind::Gradient, 8, 8, 0).sharp;
        assert!(mean_delta_e(&truth, &truth) < 1e-6);
        let mut tinted = truth.clone();
        tinted.plane_mut(0).iter_mut().for_each(|v| *v *= 1.1);
        let difference = mean_delta_e(&tinted, &truth);
        assert!((1.0..10.0).contains(&difference), "{difference}");
    }

    #[test]
    fn halo_finds_fringes_at_depth_edges() {
        let truth = render(SceneKind::Edges, 48, 48, 0);
        let mut fringed = truth.sharp.clone();
        // A bright fringe one pixel outside the left edge of the square.
        for y in 12..36 {
            for c in 0..3 {
                fringed.set(c, 11, y, 1.5);
            }
        }
        let report = halo(&fringed, &truth.sharp, &truth.depth, 2, 0.2);
        assert!(report.band_pixels > 0);
        assert!(
            report.band_error > 10.0 * report.elsewhere_error.max(1e-9),
            "{report:?}"
        );
        let clean = halo(&truth.sharp, &truth.sharp, &truth.depth, 2, 0.2);
        assert_eq!(clean.band_error, 0.0);
        let flat = halo(&truth.sharp, &truth.sharp, &vec![0.5; 48 * 48], 2, 0.2);
        assert_eq!((flat.band_pixels, flat.band_error), (0, 0.0));
        let everywhere = halo(&truth.sharp, &truth.sharp, &truth.depth, 48, 0.2);
        assert_eq!(everywhere.elsewhere_error, 0.0);
    }

    #[test]
    fn acutance_prefers_sharp_images() {
        let truth = render(SceneKind::Hairs, 48, 48, 3).sharp;
        assert!(acutance(&truth) > 2.0 * acutance(&blurred(&truth, 2.0)));
        assert_eq!(acutance(&Image::new(2, 8, 3).unwrap()), 0.0);
        assert_eq!(acutance(&Image::new(8, 2, 3).unwrap()), 0.0);
    }

    #[test]
    fn registration_errors() {
        let truth = Similarity {
            dx: 1.0,
            dy: 0.0,
            rotation_degrees: 0.5,
            scale: 1.01,
        };
        let exact = registration_error(&truth, &truth, 100, 80);
        assert_eq!(
            (
                exact.corner_pixels,
                exact.rotation_degrees,
                exact.scale_percent
            ),
            (0.0, 0.0, 0.0)
        );
        let off = Similarity { dx: 1.3, ..truth };
        let error = registration_error(&off, &truth, 100, 80);
        assert!((error.corner_pixels - 0.3).abs() < 1e-9);
        let scaled = Similarity {
            scale: 1.0101,
            ..truth
        };
        assert!((registration_error(&scaled, &truth, 100, 80).scale_percent - 0.0099).abs() < 1e-3);
    }

    #[test]
    #[should_panic(expected = "images must have the same size and channels")]
    fn sizes_must_match() {
        let _ = psnr(&Image::new(2, 2, 3).unwrap(), &Image::new(2, 3, 3).unwrap());
    }

    #[test]
    #[should_panic(expected = "images must have the same size and channels")]
    fn widths_must_match() {
        let _ = psnr(&Image::new(3, 2, 3).unwrap(), &Image::new(2, 2, 3).unwrap());
    }

    #[test]
    #[should_panic(expected = "images must have the same size and channels")]
    fn channels_must_match() {
        let _ = psnr(&Image::new(2, 2, 1).unwrap(), &Image::new(2, 2, 3).unwrap());
    }

    #[test]
    #[should_panic(expected = "depth map size")]
    fn depth_must_match() {
        let image = Image::new(2, 2, 3).unwrap();
        let _ = halo(&image, &image, &[0.0], 1, 0.1);
    }
}
