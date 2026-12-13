//! Lateral chromatic aberration: the lens magnifies red and blue slightly
//! differently from green. A radial polynomial `r' = r · (1 + a + b·r²/R²)`
//! about the image center (R = half the diagonal; the radial distortion
//! model of D. C. Brown, "Decentering distortion of lenses", Photogrammetric
//! Engineering 32(3), 1966, applied per color channel) is fitted for red and
//! blue against green with the ECC criterion, so the channels' different
//! brightness does not matter.

use stackwerk_core::Image;

use crate::ecc::{MAX_PARAMETERS, Parameters, Pyramid, Warp, iterate};
use crate::plane::Plane;

/// Coefficients beyond this are not lateral chromatic aberration.
const MAX_COEFFICIENT: f64 = 0.01;
/// Channels must share this much structure for a trustworthy fit.
const MIN_CORRELATION: f64 = 0.5;

/// A radial magnification about the image center.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Radial {
    /// Constant magnification change.
    pub a: f64,
    /// Change growing with the squared distance from the center.
    pub b: f64,
}

impl Radial {
    /// Where a point of the corrected channel lies in the recorded channel
    /// of a `width × height` image.
    #[must_use]
    pub fn apply(&self, (x, y): (f64, f64), width: usize, height: usize) -> (f64, f64) {
        let (cx, cy) = ((width as f64 - 1.0) / 2.0, (height as f64 - 1.0) / 2.0);
        let (dx, dy) = (x - cx, y - cy);
        let factor = 1.0 + self.a + self.b * (dx * dx + dy * dy) / (cx * cx + cy * cy).max(1e-12);
        (cx + dx * factor, cy + dy * factor)
    }
}

/// The correction of red and blue relative to green.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ChromaticAberration {
    /// Red channel.
    pub red: Radial,
    /// Blue channel.
    pub blue: Radial,
}

/// The radial model in centered coordinates.
struct RadialWarp {
    radius2: f64,
}

impl Warp for RadialWarp {
    /// Only the magnification `a` is fitted: the curvature `b` is poorly
    /// determined when the corners lack detail (blurred backgrounds), and a
    /// wrong curvature would add color fringes exactly there.
    fn count(&self) -> usize {
        1
    }

    fn point(&self, p: &Parameters, (x, y): (f64, f64)) -> (f64, f64) {
        let factor = 1.0 + p[0] + p[1] * (x * x + y * y) / self.radius2;
        (x * factor, y * factor)
    }

    fn jacobian(&self, _: &Parameters, (x, y): (f64, f64), out: &mut [(f64, f64); MAX_PARAMETERS]) {
        let r = (x * x + y * y) / self.radius2;
        out[0] = (x, y);
        out[1] = (x * r, y * r);
    }
}

/// Fits the radial model of one channel against green, coarse to fine.
fn fit(green: &Pyramid, channel: &Pyramid) -> Option<Radial> {
    let mut p = [0.0; MAX_PARAMETERS];
    let mut correlation = 0.0;
    for level in (0..=green.level_for(512)).rev() {
        let (template, image) = (green.level(level), channel.level(level));
        let (cx, cy) = (
            (template.width as f64 - 1.0) / 2.0,
            (template.height as f64 - 1.0) / 2.0,
        );
        let warp = RadialWarp {
            radius2: (cx * cx + cy * cy).max(1e-12),
        };
        correlation = iterate(template, image, &warp, &mut p, 30, 1e-3, 1 << 21)?.0;
    }
    let plausible = p[0].abs() <= MAX_COEFFICIENT && p[1].abs() <= MAX_COEFFICIENT;
    (plausible && correlation >= MIN_CORRELATION).then_some(Radial { a: p[0], b: p[1] })
}

/// Estimates the lateral chromatic aberration of an RGB image; `None` for
/// other images or when the channels give no reliable fit.
#[must_use]
pub fn estimate_chromatic_aberration(image: &Image) -> Option<ChromaticAberration> {
    if image.channels() < 3 {
        return None;
    }
    // The model is scale-free, so large images are measured at half size.
    let factor = if image.width().min(image.height()) >= 2048 {
        2
    } else {
        1
    };
    let pyramid = |channel: usize| Pyramid::new(&Plane::channel(image, channel).shrink(factor));
    let green = pyramid(1);
    Some(ChromaticAberration {
        red: fit(&green, &pyramid(0))?,
        blue: fit(&green, &pyramid(2))?,
    })
}

#[cfg(test)]
mod tests {
    use stackwerk_lab::warp::{Similarity, warp};
    use stackwerk_lab::{SceneKind, render};

    use super::*;

    #[test]
    fn measures_red_and_blue_magnification() {
        let color = render(SceneKind::Hairs, 256, 192, 3).sharp;
        let gray = Plane::luminance(&color).data;
        let image = Image::from_planes(256, 192, vec![gray.clone(), gray.clone(), gray]).unwrap();
        let ca = 0.002;
        let channels = [
            (
                0,
                Similarity {
                    scale: 1.0 + ca,
                    ..Similarity::IDENTITY
                },
            ),
            (
                2,
                Similarity {
                    scale: 1.0 - ca,
                    ..Similarity::IDENTITY
                },
            ),
        ];
        let fringed = warp(&image, &Similarity::IDENTITY, &channels);
        let estimate = estimate_chromatic_aberration(&fringed).unwrap();
        // Corner shift of the residual model, in pixels.
        let corner = |r: &Radial, s: f64| {
            let (x, _) = r.apply((0.0, 0.0), 256, 192);
            (x - (127.5 - 127.5 * s)).abs()
        };
        assert!(corner(&estimate.red, 1.0 + ca) < 0.02, "{estimate:?}");
        assert!(corner(&estimate.blue, 1.0 - ca) < 0.02, "{estimate:?}");
    }

    #[test]
    fn radial_points() {
        let r = Radial { a: 0.01, b: 0.0 };
        assert_eq!(r.apply((4.5, 4.5), 10, 10), (4.5, 4.5));
        let (x, _) = r.apply((9.0, 4.5), 10, 10);
        assert!((x - (4.5 + 4.5 * 1.01)).abs() < 1e-12);
        let curved = Radial { a: 0.0, b: 0.1 };
        let (x, y) = curved.apply((9.0, 9.0), 10, 10);
        assert!((x - (4.5 + 4.5 * 1.1)).abs() < 1e-12);
        assert!((y - x).abs() < 1e-12);
        assert_eq!(Radial::default().apply((1.0, 1.0), 1, 1), (1.0, 1.0));
    }

    #[test]
    fn only_color_images_with_structure() {
        let gray = Image::from_planes(4, 4, vec![vec![0.5; 16]]).unwrap();
        assert_eq!(estimate_chromatic_aberration(&gray), None);
        let flat = Image::from_planes(80, 80, vec![vec![0.5; 6400]; 3]).unwrap();
        assert_eq!(estimate_chromatic_aberration(&flat), None);
        // Unrelated channels give an implausible fit.
        let a = render(SceneKind::Hairs, 128, 96, 1).sharp;
        let b = render(SceneKind::Texture, 128, 96, 2).sharp;
        let mixed = Image::from_planes(
            128,
            96,
            vec![
                b.plane(0).to_vec(),
                a.plane(1).to_vec(),
                a.plane(2).to_vec(),
            ],
        )
        .unwrap();
        assert_eq!(estimate_chromatic_aberration(&mixed), None);
    }

    #[test]
    fn large_images_are_measured_at_half_size() {
        let image = Image::from_planes(
            2048,
            2048,
            vec![
                (0..2048 * 2048)
                    .map(|i| ((i % 2048) / 64 % 2) as f32)
                    .collect();
                3
            ],
        )
        .unwrap();
        let estimate = estimate_chromatic_aberration(&image);
        assert!(estimate.is_none_or(|e| e.red.a.abs() < 1e-3));
    }
}
