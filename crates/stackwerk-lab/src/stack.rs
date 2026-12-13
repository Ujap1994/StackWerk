//! The synthetic focus-stack generator.
//!
//! Defocus follows the thin-lens model: the blur circle grows linearly with
//! the distance between a point's depth and the focus plane. The blur is
//! approximated by a Gaussian whose standard deviation is proportional to
//! that circle (A. P. Pentland, "A new sense for depth of field", IEEE PAMI
//! 9(4), 1987). Occlusion at depth discontinuities is modeled by blurring
//! depth layers separately and compositing them from far to near, so blurred
//! foreground spills over the background as it does in a real lens.

use rayon::prelude::*;
use stackwerk_core::Image;

use crate::filter::gaussian_blur;
use crate::rng::Rng;
use crate::scene::GroundTruth;
use crate::warp::{Similarity, warp};

/// How a synthetic stack is made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StackConfig {
    /// Number of frames (focus planes from near to far).
    pub frames: usize,
    /// Gaussian blur (standard deviation in pixels) one full depth unit away
    /// from the focus plane.
    pub max_blur: f32,
    /// Number of depth layers for occlusion-aware blurring.
    pub layers: usize,
    /// Magnification change from the first to the last frame (focus breathing).
    pub breathing: f64,
    /// Standard deviation of random sub-pixel shifts in pixels.
    pub shift: f64,
    /// Standard deviation of random rotations in degrees.
    pub rotation: f64,
    /// Standard deviation of the per-frame exposure gain (flicker).
    pub flicker: f64,
    /// Photons at full scale for shot noise (0 = no noise).
    pub photons: f64,
    /// Read noise standard deviation (relative to full scale).
    pub read_noise: f64,
    /// Lateral chromatic aberration: red is magnified, blue shrunk by this factor.
    pub chromatic_aberration: f64,
    /// Seed of all random choices.
    pub seed: u64,
}

impl Default for StackConfig {
    /// A realistic macro stack: 12 frames, mild breathing, shifts, flicker
    /// and noise.
    fn default() -> Self {
        Self {
            frames: 12,
            max_blur: 8.0,
            layers: 24,
            breathing: 0.02,
            shift: 0.6,
            rotation: 0.05,
            flicker: 0.01,
            photons: 20_000.0,
            read_noise: 0.001,
            chromatic_aberration: 0.0005,
            seed: 1,
        }
    }
}

impl StackConfig {
    /// A stack with focus changes only: no motion, flicker, noise or aberration.
    #[must_use]
    pub fn ideal(frames: usize) -> Self {
        Self {
            frames,
            breathing: 0.0,
            shift: 0.0,
            rotation: 0.0,
            flicker: 0.0,
            photons: 0.0,
            read_noise: 0.0,
            chromatic_aberration: 0.0,
            ..Self::default()
        }
    }
}

/// A generated stack and the truth about every frame.
#[derive(Debug, Clone, PartialEq)]
pub struct SyntheticStack {
    /// The frames in focus order (near to far).
    pub frames: Vec<Image>,
    /// Focus depth of each frame (0 = near, 1 = far).
    pub focus: Vec<f32>,
    /// How each frame is displaced relative to the scene.
    pub transforms: Vec<Similarity>,
    /// Exposure gain of each frame.
    pub gains: Vec<f32>,
}

/// The scene as seen with the focus plane at `focus`: layered defocus blur.
///
/// Each object is cut into depth layers that are blurred by their distance
/// from the focus plane; a pixel belongs to the two layers around its depth
/// with linear weights, so the blur changes smoothly with depth. The layers
/// of one object add up without hiding each other: a continuous surface, such
/// as a slanted plane, does not occlude itself, so its blurred image keeps
/// its geometry. Separate objects are
/// composited far to near, and a blurred foreground spills over what lies
/// behind it.
///
/// # Panics
///
/// Never for a valid ground truth (the depth map matches the image).
#[must_use]
pub fn defocus(truth: &GroundTruth, focus: f32, max_blur: f32, layers: usize) -> Image {
    let (w, h) = (truth.sharp.width(), truth.sharp.height());
    let layers = layers.max(1);
    // Weight of `layer` for a pixel at `depth` (layer centers at (l + ½) / n).
    let weight = |depth: f32, layer: usize| {
        let position = (depth * layers as f32 - 0.5).clamp(0.0, (layers - 1) as f32);
        (1.0 - (position - layer as f32).abs()).max(0.0)
    };
    // Objects from far to near by their mean depth.
    let mut objects: Vec<(u16, f32)> = Vec::new();
    let mut ids: Vec<u16> = truth.objects.clone();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let (sum, count) = truth
            .objects
            .iter()
            .zip(&truth.depth)
            .filter(|(o, _)| **o == id)
            .fold((0.0, 0.0), |(s, n), (_, d)| (s + d, n + 1.0));
        objects.push((id, sum / count));
    }
    objects.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut color = vec![vec![0.0f32; w * h]; 3];
    let mut coverage = vec![0.0f32; w * h];
    for (id, _) in objects {
        let mut object_color = vec![vec![0.0f32; w * h]; 3];
        let mut object_alpha = vec![0.0f32; w * h];
        for layer in 0..layers {
            let alpha: Vec<f32> = truth
                .depth
                .iter()
                .zip(&truth.objects)
                .map(|(&d, &o)| if o == id { weight(d, layer) } else { 0.0 })
                .collect();
            if alpha.iter().all(|&a| a == 0.0) {
                continue;
            }
            let depth = (layer as f32 + 0.5) / layers as f32;
            let sigma = max_blur * (depth - focus).abs();
            // The layer's coverage and premultiplied colors, blurred in parallel.
            let mut planes = vec![alpha.clone()];
            for channel in 0..3 {
                planes.push(
                    truth
                        .sharp
                        .plane(channel)
                        .iter()
                        .zip(&alpha)
                        .map(|(c, a)| c * a)
                        .collect(),
                );
            }
            let blurred: Vec<Vec<f32>> = planes
                .par_iter()
                .map(|p| gaussian_blur(p, w, h, sigma, None))
                .collect();
            for (sum, value) in object_alpha.iter_mut().zip(&blurred[0]) {
                *sum += value;
            }
            for (sum, plane) in object_color.iter_mut().zip(&blurred[1..]) {
                for (s, value) in sum.iter_mut().zip(plane) {
                    *s += value;
                }
            }
        }
        // Composite the object over everything farther away. Within the
        // object every point spreads its light with its own centered kernel
        // (no normalization), so blurred structures stay where they are.
        for (accumulated, own) in color.iter_mut().zip(&object_color) {
            for i in 0..w * h {
                accumulated[i] = own[i] + (1.0 - object_alpha[i].min(1.0)) * accumulated[i];
            }
        }
        for (cover, &alpha) in coverage.iter_mut().zip(&object_alpha) {
            let alpha = alpha.min(1.0);
            *cover = alpha + (1.0 - alpha) * *cover;
        }
    }
    // Normalize where blurred layers leave gaps.
    for plane in &mut color {
        for (value, &cover) in plane.iter_mut().zip(&coverage) {
            *value /= cover.max(1e-6);
        }
    }
    Image::from_planes(w, h, color).expect("valid size")
}

/// Generates a focus stack of `truth`.
///
/// # Panics
///
/// If `config.frames` is zero.
#[must_use]
pub fn generate(truth: &GroundTruth, config: &StackConfig) -> SyntheticStack {
    assert!(config.frames > 0, "a stack needs at least one frame");
    let mut rng = Rng::new(config.seed);
    let count = config.frames;
    let mut stack = SyntheticStack {
        frames: Vec::new(),
        focus: Vec::new(),
        transforms: Vec::new(),
        gains: Vec::new(),
    };
    for k in 0..count {
        let focus = if count == 1 {
            0.5
        } else {
            k as f32 / (count - 1) as f32
        };
        let transform = Similarity {
            dx: config.shift * rng.normal(),
            dy: config.shift * rng.normal(),
            rotation_degrees: config.rotation * rng.normal(),
            scale: 1.0 + config.breathing * (f64::from(focus) - 0.5),
        };
        let gain = (1.0 + config.flicker * rng.normal()) as f32;
        let mut frame = defocus(truth, focus, config.max_blur, config.layers);
        let ca = config.chromatic_aberration;
        let channels = [
            (
                0,
                Similarity {
                    scale: transform.scale * (1.0 + ca),
                    ..transform
                },
            ),
            (
                2,
                Similarity {
                    scale: transform.scale * (1.0 - ca),
                    ..transform
                },
            ),
        ];
        frame = warp(&frame, &transform, if ca == 0.0 { &[] } else { &channels });
        for c in 0..frame.channels() {
            for value in frame.plane_mut(c) {
                let exposed = f64::from(*value * gain);
                let shot = if config.photons > 0.0 {
                    (exposed.max(0.0) / config.photons).sqrt() * rng.normal()
                } else {
                    0.0
                };
                let read = config.read_noise * rng.normal();
                *value = (exposed + shot + read) as f32;
            }
        }
        stack.frames.push(frame);
        stack.focus.push(focus);
        stack.transforms.push(transform);
        stack.gains.push(gain);
    }
    stack
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::luminance;
    use crate::scene::{SceneKind, render};

    fn acutance(image: &Image) -> f32 {
        let y = luminance(image);
        let w = image.width();
        (1..y.len())
            .filter(|i| i % w != 0)
            .map(|i| (y[i] - y[i - 1]).abs())
            .sum()
    }

    #[test]
    fn in_focus_planes_are_sharp() {
        let mut truth = render(SceneKind::Texture, 40, 24, 2);
        truth.depth.iter_mut().for_each(|d| *d = 0.5);
        let sharp = defocus(&truth, 0.5, 8.0, 10);
        let max_error = sharp
            .planes()
            .iter()
            .zip(truth.sharp.planes())
            .flat_map(|(a, b)| a.iter().zip(b).map(|(x, y)| (x - y).abs()))
            .fold(0.0, f32::max);
        // The layer center is 0.05 away from the plane: blur ≤ 0.4 px.
        assert!(max_error < 0.15, "{max_error}");
        let blurred = defocus(&truth, 0.0, 8.0, 10);
        assert!(acutance(&blurred) < 0.5 * acutance(&sharp));
    }

    #[test]
    fn each_frame_is_sharpest_at_its_own_depth() {
        let truth = render(SceneKind::Texture, 64, 16, 4); // depth 0.15 … 0.85 from left to right
        let stack = generate(&truth, &StackConfig::ideal(5));
        assert_eq!(stack.focus, vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        let columns = |image: &Image, from: usize, to: usize| {
            let y = luminance(image);
            (0..16)
                .flat_map(|row| (from + 1..to).map(move |x| (row, x)))
                .map(|(row, x)| (y[row * 64 + x] - y[row * 64 + x - 1]).abs())
                .sum::<f32>()
        };
        // Left (near) is sharpest in frame 0, right (far) in frame 4.
        assert!(columns(&stack.frames[0], 0, 12) > columns(&stack.frames[4], 0, 12));
        assert!(columns(&stack.frames[4], 52, 64) > columns(&stack.frames[0], 52, 64));
        assert!(stack.transforms.iter().all(|t| *t == Similarity::IDENTITY));
        assert!(stack.gains.iter().all(|&g| g == 1.0));
    }

    #[test]
    fn continuous_surfaces_keep_their_geometry() {
        // A bright line on a slanted plane: its blur must stay centered. The
        // model is linear, so the line's own contribution is the difference
        // of the scene with and without it.
        let (w, h) = (96, 8);
        let scene = |line: bool| GroundTruth {
            sharp: Image::from_planes(
                w,
                h,
                vec![
                    (0..w * h)
                        .map(|i| if line && i % w == 48 { 1.0 } else { 0.2 })
                        .collect();
                    3
                ],
            )
            .unwrap(),
            depth: (0..w * h)
                .map(|i| 0.15 + 0.7 * (i % w) as f32 / w as f32)
                .collect(),
            objects: vec![0; w * h],
        };
        let with = defocus(&scene(true), 0.0, 8.0, 24);
        let without = defocus(&scene(false), 0.0, 8.0, 24);
        let row = 4 * w..5 * w;
        let (moment, mass) = with.plane(1)[row.clone()]
            .iter()
            .zip(&without.plane(1)[row])
            .enumerate()
            .fold((0.0, 0.0), |(m, s), (x, (a, b))| {
                (m + x as f32 * (a - b), s + (a - b))
            });
        let center = moment / mass;
        assert!((center - 48.0).abs() < 0.02, "{center}");
        // A plain slanted surface stays plain.
        let ripple = without.plane(1)[4 * w + 10..5 * w - 10]
            .iter()
            .map(|v| (v - 0.2).abs())
            .fold(0.0, f32::max);
        assert!(ripple < 0.002, "{ripple}");
    }

    #[test]
    fn occluding_foreground_spills_over_the_background() {
        let truth = render(SceneKind::Edges, 48, 48, 0);
        let focused_far = defocus(&truth, 0.95, 10.0, 12);
        // Just outside the foreground square, the blurred checkers darken the
        // bright background.
        let outside = focused_far.get(1, 10, 24);
        assert!(outside < 0.85, "{outside}");
        // Far from the square the background stays as it is.
        assert!((focused_far.get(1, 1, 1) - 0.88).abs() < 0.02);
    }

    #[test]
    fn records_motion_flicker_and_noise() {
        let truth = render(SceneKind::Gradient, 32, 32, 1);
        let config = StackConfig {
            frames: 3,
            ..StackConfig::default()
        };
        let stack = generate(&truth, &config);
        assert_eq!(stack.frames.len(), 3);
        assert!(stack.transforms[0].scale < 1.0);
        assert!(stack.transforms[2].scale > 1.0);
        assert!(stack.transforms.iter().all(|t| t.dx.abs() > 0.0));
        assert!(stack.gains.iter().any(|&g| g != 1.0));
        assert_eq!(generate(&truth, &config), stack);

        // Noise level matches the model on a flat field.
        let flat = GroundTruth {
            sharp: Image::from_planes(64, 64, vec![vec![0.25; 4096]; 3]).unwrap(),
            depth: vec![0.5; 4096],
            objects: vec![0; 4096],
        };
        let noisy = generate(
            &flat,
            &StackConfig {
                photons: 1000.0,
                read_noise: 0.0,
                ..StackConfig::ideal(1)
            },
        );
        let values = noisy.frames[0].plane(1);
        let mean = values.iter().sum::<f32>() / 4096.0;
        let std = (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / 4096.0).sqrt();
        let expected = (0.25f32 / 1000.0).sqrt();
        assert!(
            (std - expected).abs() / expected < 0.1,
            "{std} vs {expected}"
        );
        assert_eq!(noisy.focus, vec![0.5]);
    }

    #[test]
    fn chromatic_aberration_separates_red_and_blue() {
        let truth = render(SceneKind::Edges, 64, 64, 0);
        let config = StackConfig {
            chromatic_aberration: 0.03,
            max_blur: 0.0,
            ..StackConfig::ideal(1)
        };
        let frame = &generate(&truth, &config).frames[0];
        // Near the right edge of the square, red and blue no longer coincide.
        let differs = (0..64).any(|x| (frame.get(0, x, 20) - frame.get(2, x, 20)).abs() > 0.1);
        assert!(differs);
    }

    #[test]
    #[should_panic(expected = "a stack needs at least one frame")]
    fn empty_stacks_panic() {
        let truth = render(SceneKind::Edges, 4, 4, 0);
        let _ = generate(&truth, &StackConfig::ideal(0));
    }
}
