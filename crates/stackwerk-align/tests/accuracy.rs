//! Alignment accuracy against synthetic ground truth (ROADMAP §6.3):
//! translation ≤ 0.05 px, rotation ≤ 0.01°, scale ≤ 0.05 % for every frame.
//!
//! The error of strongly defocused frames is limited by the detail they
//! carry and falls with the image size (about 0.09 px at 256 × 192, 0.03 px
//! at 960 × 720 on these stacks). The gates are measured at 960 × 720, still
//! far fewer pixels than a real frame.

#![allow(clippy::cast_precision_loss, clippy::unwrap_used)]

use stackwerk_align::{AlignOptions, StackAlignment, Strategy, Transform, align_stack};
use stackwerk_lab::{SceneKind, Similarity, StackConfig, SyntheticStack, generate, render};

const WIDTH: usize = 960;
const HEIGHT: usize = 720;

/// The gates of ROADMAP §6.3.
const MAX_TRANSLATION: f64 = 0.05;
const MAX_ROTATION: f64 = 0.01;
const MAX_SCALE_PERCENT: f64 = 0.05;

fn truth(s: &Similarity) -> Transform {
    let center = ((WIDTH as f64 - 1.0) / 2.0, (HEIGHT as f64 - 1.0) / 2.0);
    Transform::similarity(s.rotation_degrees, s.scale, center, (s.dx, s.dy))
}

/// Worst translation (px, at the image center), rotation (°) and scale (%)
/// errors over all frames.
fn errors(alignment: &StackAlignment, stack: &SyntheticStack) -> (f64, f64, f64) {
    let reference = truth(&stack.transforms[alignment.frames[alignment.reference].index]);
    let back = reference.inverse().unwrap();
    let center = ((WIDTH as f64 - 1.0) / 2.0, (HEIGHT as f64 - 1.0) / 2.0);
    let mut worst = (0.0f64, 0.0f64, 0.0f64);
    for frame in &alignment.frames {
        let expected = truth(&stack.transforms[frame.index]).then(&back);
        let (ex, ey) = expected.apply(center);
        let (fx, fy) = frame.transform.apply(center);
        let (er, es) = expected.rotation_and_scale();
        let (fr, fs) = frame.transform.rotation_and_scale();
        worst.0 = worst.0.max((ex - fx).hypot(ey - fy));
        worst.1 = worst.1.max((er - fr).abs());
        worst.2 = worst.2.max(100.0 * (fs / es - 1.0).abs());
    }
    worst
}

fn run(
    kind: SceneKind,
    config: &StackConfig,
    options: &AlignOptions,
) -> (StackAlignment, SyntheticStack) {
    let stack = generate(&render(kind, WIDTH, HEIGHT, config.seed), config);
    let alignment = align_stack(&stack.frames, &[], options).unwrap();
    (alignment, stack)
}

fn assert_gates(name: &str, (translation, rotation, scale): (f64, f64, f64)) {
    assert!(
        translation <= MAX_TRANSLATION,
        "{name}: translation {translation} px"
    );
    assert!(rotation <= MAX_ROTATION, "{name}: rotation {rotation}°");
    assert!(scale <= MAX_SCALE_PERCENT, "{name}: scale {scale} %");
}

#[test]
#[cfg_attr(
    coverage_nightly,
    ignore = "quality gate; runs uninstrumented in `npm run test:quality`"
)]
fn realistic_stacks_meet_the_gates() {
    for (kind, seed) in [(SceneKind::Texture, 1), (SceneKind::Hairs, 2)] {
        let config = StackConfig {
            seed,
            ..StackConfig::default()
        };
        let (alignment, stack) = run(kind, &config, &AlignOptions::default());
        assert_gates(&format!("{kind:?}"), errors(&alignment, &stack));
        assert!(
            alignment.frames.iter().all(|f| !f.is_outlier()),
            "{:?}",
            alignment.frames
        );
    }
}

#[test]
#[cfg_attr(
    coverage_nightly,
    ignore = "quality gate; runs uninstrumented in `npm run test:quality`"
)]
fn every_strategy_meets_the_gates() {
    let config = StackConfig {
        seed: 3,
        ..StackConfig::default()
    };
    for strategy in [Strategy::Chained, Strategy::Direct] {
        let options = AlignOptions {
            strategy,
            ..AlignOptions::default()
        };
        let (alignment, stack) = run(SceneKind::Texture, &config, &options);
        assert_gates(&format!("{strategy:?}"), errors(&alignment, &stack));
    }
}

#[test]
#[cfg_attr(
    coverage_nightly,
    ignore = "quality gate; runs uninstrumented in `npm run test:quality`"
)]
fn robust_to_noise_and_flicker() {
    let config = StackConfig {
        seed: 4,
        flicker: 0.08,
        photons: 4_000.0,
        read_noise: 0.003,
        ..StackConfig::default()
    };
    let (alignment, stack) = run(SceneKind::Texture, &config, &AlignOptions::default());
    assert_gates("noise and flicker", errors(&alignment, &stack));
    // Exposure: the frame's gain relative to the reference's.
    let reference_gain = f64::from(stack.gains[alignment.frames[alignment.reference].index]);
    for frame in &alignment.frames {
        let expected = f64::from(stack.gains[frame.index]) / reference_gain;
        for exposure in &frame.exposure {
            let error = (exposure.gain + exposure.offset / 0.3) / expected - 1.0;
            assert!(
                error.abs() < 0.01,
                "frame {}: {exposure:?} vs {expected}",
                frame.index
            );
        }
    }
}

#[test]
#[cfg_attr(
    coverage_nightly,
    ignore = "quality gate; runs uninstrumented in `npm run test:quality`"
)]
fn measures_lateral_chromatic_aberration() {
    let config = StackConfig {
        seed: 5,
        chromatic_aberration: 0.001,
        ..StackConfig::default()
    };
    // The edges scene shares its structure across the color channels.
    let (alignment, _) = run(SceneKind::Edges, &config, &AlignOptions::default());
    for frame in &alignment.frames {
        let ca = frame.chromatic.unwrap();
        // Channel shift error in pixels at the corners of the checkered
        // square (half the image radius), the outermost detail of the scene.
        let radius = 0.5 * ((WIDTH as f64 - 1.0) / 2.0).hypot((HEIGHT as f64 - 1.0) / 2.0);
        let red = (ca.red.a + 0.25 * ca.red.b - 0.001) * radius;
        let blue = (ca.blue.a + 0.25 * ca.blue.b + 0.001) * radius;
        assert!(
            red.abs() < 0.05 && blue.abs() < 0.05,
            "frame {}: {ca:?}",
            frame.index
        );
    }
}
