//! Fusion quality against synthetic ground truth (ROADMAP §6.3).

#![allow(clippy::cast_precision_loss, clippy::unwrap_used)]

use stackwerk_core::Image;
use stackwerk_fuse::{
    DepthMapFusion, DepthMapOptions, PyramidFusion, PyramidOptions, WeightedFusion, WeightedOptions,
};
use stackwerk_lab::{SceneKind, StackConfig, generate, halo, mean_delta_e, psnr, render, ssim};

const WIDTH: usize = 384;
const HEIGHT: usize = 288;
const FRAMES: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    DepthMap,
    Pyramid,
    Weighted,
}

fn fuse(method: Method, frames: &[Image]) -> Image {
    let (w, h, c) = (frames[0].width(), frames[0].height(), frames[0].channels());
    match method {
        Method::DepthMap => {
            let mut fusion = DepthMapFusion::new(w, h, c, DepthMapOptions::default());
            for (k, frame) in frames.iter().enumerate() {
                fusion.observe(k, frame, None);
            }
            fusion.plan();
            for (k, frame) in frames.iter().enumerate() {
                fusion.compose(k, frame, None);
            }
            fusion.finish()
        }
        Method::Pyramid => {
            let mut fusion = PyramidFusion::new(w, h, c, PyramidOptions::default());
            for frame in frames {
                fusion.add(frame, None);
            }
            fusion.finish()
        }
        Method::Weighted => {
            let mut fusion = WeightedFusion::new(w, h, c, WeightedOptions::default());
            for frame in frames {
                fusion.add(frame, None);
            }
            fusion.finish()
        }
    }
}

/// SSIM, mean ΔE2000, PSNR and the halo ratio (band error / elsewhere error).
fn measure(method: Method, kind: SceneKind, noisy: bool) -> (f64, f64, f64, f64) {
    let truth = render(kind, WIDTH, HEIGHT, 7);
    let mut config = StackConfig::ideal(FRAMES);
    if noisy {
        config = StackConfig {
            photons: 20_000.0,
            read_noise: 0.001,
            seed: 7,
            ..config
        };
    }
    let stack = generate(&truth, &config);
    let result = fuse(method, &stack.frames);
    let report = halo(&result, &truth.sharp, &truth.depth, 3, 0.2);
    let ratio = if report.band_pixels == 0 {
        1.0
    } else {
        report.band_error / report.elsewhere_error.max(1e-9)
    };
    (
        ssim(&result, &truth.sharp),
        mean_delta_e(&result, &truth.sharp),
        psnr(&result, &truth.sharp),
        ratio,
    )
}

/// Recorded baselines (v0.4.0): minimum SSIM, maximum mean ΔE2000 and
/// maximum halo ratio per scene, noise and method. They may only become
/// stricter. Scenes without depth steps have no halo band.
const BASELINES: [(SceneKind, bool, Method, f64, f64, Option<f64>); 30] = [
    (
        SceneKind::Texture,
        false,
        Method::DepthMap,
        0.9982,
        0.358,
        None,
    ),
    (
        SceneKind::Texture,
        false,
        Method::Pyramid,
        0.9981,
        0.411,
        None,
    ),
    (
        SceneKind::Texture,
        false,
        Method::Weighted,
        0.9979,
        0.415,
        None,
    ),
    (
        SceneKind::Hairs,
        false,
        Method::DepthMap,
        0.9679,
        2.182,
        Some(6.51),
    ),
    (
        SceneKind::Hairs,
        false,
        Method::Pyramid,
        0.9669,
        2.244,
        Some(4.09),
    ),
    (
        SceneKind::Hairs,
        false,
        Method::Weighted,
        0.9668,
        2.240,
        Some(4.52),
    ),
    (
        SceneKind::Edges,
        false,
        Method::DepthMap,
        0.9993,
        0.565,
        Some(2.03),
    ),
    (
        SceneKind::Edges,
        false,
        Method::Pyramid,
        0.9987,
        1.180,
        Some(1.53),
    ),
    (
        SceneKind::Edges,
        false,
        Method::Weighted,
        0.9995,
        0.392,
        Some(2.03),
    ),
    (
        SceneKind::Specular,
        false,
        Method::DepthMap,
        0.9981,
        0.365,
        Some(4.56),
    ),
    (
        SceneKind::Specular,
        false,
        Method::Pyramid,
        0.9982,
        0.436,
        Some(6.84),
    ),
    (
        SceneKind::Specular,
        false,
        Method::Weighted,
        0.9978,
        0.431,
        Some(3.93),
    ),
    (
        SceneKind::Gradient,
        false,
        Method::DepthMap,
        0.9993,
        0.019,
        None,
    ),
    (
        SceneKind::Gradient,
        false,
        Method::Pyramid,
        0.9993,
        0.024,
        None,
    ),
    (
        SceneKind::Gradient,
        false,
        Method::Weighted,
        0.9992,
        0.019,
        None,
    ),
    (
        SceneKind::Texture,
        true,
        Method::DepthMap,
        0.9934,
        0.819,
        None,
    ),
    (
        SceneKind::Texture,
        true,
        Method::Pyramid,
        0.9929,
        0.831,
        None,
    ),
    (
        SceneKind::Texture,
        true,
        Method::Weighted,
        0.9933,
        0.827,
        None,
    ),
    (
        SceneKind::Hairs,
        true,
        Method::DepthMap,
        0.9624,
        2.549,
        Some(4.78),
    ),
    (
        SceneKind::Hairs,
        true,
        Method::Pyramid,
        0.9611,
        2.578,
        Some(3.54),
    ),
    (
        SceneKind::Hairs,
        true,
        Method::Weighted,
        0.9614,
        2.591,
        Some(3.66),
    ),
    (
        SceneKind::Edges,
        true,
        Method::DepthMap,
        0.9743,
        1.999,
        Some(1.37),
    ),
    (
        SceneKind::Edges,
        true,
        Method::Pyramid,
        0.9792,
        1.986,
        Some(1.24),
    ),
    (
        SceneKind::Edges,
        true,
        Method::Weighted,
        0.9768,
        1.650,
        Some(1.34),
    ),
    (
        SceneKind::Specular,
        true,
        Method::DepthMap,
        0.9928,
        1.102,
        Some(2.42),
    ),
    (
        SceneKind::Specular,
        true,
        Method::Pyramid,
        0.9937,
        1.078,
        Some(2.95),
    ),
    (
        SceneKind::Specular,
        true,
        Method::Weighted,
        0.9939,
        1.071,
        Some(2.58),
    ),
    (
        SceneKind::Gradient,
        true,
        Method::DepthMap,
        0.9827,
        0.477,
        None,
    ),
    (
        SceneKind::Gradient,
        true,
        Method::Pyramid,
        0.9836,
        0.431,
        None,
    ),
    (
        SceneKind::Gradient,
        true,
        Method::Weighted,
        0.9837,
        0.446,
        None,
    ),
];

#[test]
#[cfg_attr(
    coverage_nightly,
    ignore = "quality gate; runs uninstrumented in `npm run test:quality`"
)]
fn every_method_meets_its_baseline() {
    for (kind, noisy, method, min_ssim, max_delta_e, max_halo) in BASELINES {
        let (s, e, _, h) = measure(method, kind, noisy);
        let name = format!("{kind:?} {method:?} noisy {noisy}");
        assert!(s >= min_ssim - 0.001, "{name}: SSIM {s}");
        assert!(e <= max_delta_e + 0.02, "{name}: ΔE {e}");
        if let Some(limit) = max_halo {
            assert!(h <= limit + 0.05, "{name}: halo {h}");
        }
        // ROADMAP §6.3 for texture scenes.
        if kind == SceneKind::Texture {
            assert!(s >= 0.98, "{name}: SSIM {s}");
            assert!(e <= 1.0, "{name}: ΔE {e}");
        }
    }
}

#[test]
#[ignore = "experiment"]
fn survey() {
    for noisy in [false, true] {
        for kind in [
            SceneKind::Texture,
            SceneKind::Hairs,
            SceneKind::Edges,
            SceneKind::Specular,
            SceneKind::Gradient,
        ] {
            for method in [Method::DepthMap, Method::Pyramid, Method::Weighted] {
                let (s, e, p, h) = measure(method, kind, noisy);
                println!(
                    "noisy {noisy:<5} {kind:<8?} {method:<8?} SSIM {s:.4}  ΔE {e:.3}  PSNR {p:5.2}  halo {h:.2}"
                );
            }
        }
    }
}
