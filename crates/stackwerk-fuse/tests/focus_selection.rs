//! Chooses the default focus measure on the synthetic suite: for every
//! measure, how often the sharpest frame it finds lies within one frame of
//! the true depth, on noisy stacks of four scene types.

#![allow(clippy::cast_precision_loss, clippy::unwrap_used)]

use stackwerk_align::Plane;
use stackwerk_fuse::{FocusMeasure, FocusOptions, focus_map};
use stackwerk_lab::{SceneKind, StackConfig, generate, render};

const FRAMES: usize = 9;

/// Fraction of textured pixels whose sharpest frame is within one frame of the truth.
fn score(options: &FocusOptions) -> f64 {
    let mut hits = 0usize;
    let mut total = 0usize;
    for (kind, seed) in [
        (SceneKind::Texture, 1),
        (SceneKind::Hairs, 2),
        (SceneKind::Edges, 3),
        (SceneKind::Specular, 4),
    ] {
        let truth = render(kind, 256, 192, seed);
        let config = StackConfig {
            photons: 4_000.0,
            read_noise: 0.002,
            seed,
            ..StackConfig::ideal(FRAMES)
        };
        let stack = generate(&truth, &config);
        let maps: Vec<Vec<f32>> = stack
            .frames
            .iter()
            .map(|f| focus_map(&Plane::luminance(f), options))
            .collect();
        // Only pixels with detail in the ground truth can be judged.
        let detail = focus_map(
            &Plane::luminance(&truth.sharp),
            &FocusOptions {
                noise_aware: false,
                ..FocusOptions::default()
            },
        );
        let limit = 0.05 * detail.iter().copied().fold(0.0, f32::max);
        for i in 0..truth.depth.len() {
            if detail[i] <= limit {
                continue;
            }
            let best = (0..FRAMES)
                .max_by(|&a, &b| maps[a][i].total_cmp(&maps[b][i]))
                .unwrap();
            let expected = f64::from(truth.depth[i]) * (FRAMES - 1) as f64;
            total += 1;
            hits += usize::from((best as f64 - expected).abs() <= 1.0);
        }
    }
    hits as f64 / total as f64
}

#[test]
#[cfg_attr(
    coverage_nightly,
    ignore = "benchmark; runs uninstrumented in `npm run test:quality`"
)]
fn the_default_measure_is_among_the_best() {
    let mut results = Vec::new();
    for measure in FocusMeasure::ALL {
        for noise_aware in [false, true] {
            let options = FocusOptions {
                measure,
                noise_aware,
                ..FocusOptions::default()
            };
            results.push((score(&options), options));
        }
    }
    let best = results.iter().map(|r| r.0).fold(0.0, f64::max);
    let default = score(&FocusOptions::default());
    for (value, options) in &results {
        println!(
            "{:<22} noise-aware {:<5} {:.3}",
            format!("{:?}", options.measure),
            options.noise_aware,
            value
        );
    }
    assert!(default >= best - 0.01, "default {default} vs best {best}");
}
