//! Engine benchmarks. `node scripts/bench.mjs` runs them, normalizes every
//! timing by the `calibration` benchmark (to compare different machines) and
//! checks them against `benchmarks/baseline.json`.

// Benchmark inputs are small synthetic images; sizes fit every numeric type.
#![allow(clippy::cast_precision_loss, clippy::unwrap_used)]

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use stackwerk_align::{
    EccOptions, FrameAlignment, Interpolation, Plane, Transform, phase_correlation, refine,
    warp_frame,
};
use stackwerk_color::{SourceProfile, to_working};
use stackwerk_core::Image;
use stackwerk_fuse::{DepthMapFusion, PyramidFusion, Settings, WeightedFusion};
use stackwerk_io::{
    OutputFormat, OutputMetadata, SampleDepth, Subsampling, TiffCompression, decode, encode,
};
use stackwerk_lab::filter::gaussian_blur;
use stackwerk_lab::warp::warp;
use stackwerk_lab::{SceneKind, Similarity, StackConfig, defocus, render, ssim};

fn scene(width: usize, height: usize) -> Image {
    render(SceneKind::Hairs, width, height, 1).sharp
}

fn encoded(image: &Image, format: OutputFormat) -> Vec<u8> {
    encode(image, format, &OutputMetadata::default()).unwrap()
}

fn benches(c: &mut Criterion) {
    // A fixed reference workload: every other timing is divided by this one.
    let plane: Vec<f32> = (0..512 * 512).map(|i| (i % 97) as f32 / 97.0).collect();
    c.bench_function("calibration", |b| {
        b.iter(|| gaussian_blur(black_box(&plane), 512, 512, 2.0, None));
    });

    let image = scene(1920, 1080);
    let tiff = encoded(
        &image,
        OutputFormat::Tiff {
            depth: SampleDepth::Uint16,
            compression: TiffCompression::Deflate,
        },
    );
    let png = encoded(
        &image,
        OutputFormat::Png {
            depth: SampleDepth::Uint16,
        },
    );
    let jpeg = encoded(
        &image,
        OutputFormat::Jpeg {
            quality: 95,
            subsampling: Subsampling::Full,
        },
    );
    let dng = encoded(
        &scene(1024, 768),
        OutputFormat::Dng {
            depth: SampleDepth::Uint16,
        },
    );
    c.bench_function("decode/tiff16-deflate-2mp", |b| {
        b.iter(|| decode(black_box(&tiff)).unwrap());
    });
    c.bench_function("decode/png16-2mp", |b| {
        b.iter(|| decode(black_box(&png)).unwrap());
    });
    c.bench_function("decode/jpeg-2mp", |b| {
        b.iter(|| decode(black_box(&jpeg)).unwrap());
    });
    c.bench_function("decode/dng-linear-0.8mp", |b| {
        b.iter(|| decode(black_box(&dng)).unwrap());
    });
    c.bench_function("encode/tiff16-deflate-2mp", |b| {
        b.iter(|| {
            encoded(
                black_box(&image),
                OutputFormat::Tiff {
                    depth: SampleDepth::Uint16,
                    compression: TiffCompression::Deflate,
                },
            );
        });
    });
    c.bench_function("encode/jpeg95-2mp", |b| {
        b.iter(|| {
            encoded(
                black_box(&image),
                OutputFormat::Jpeg {
                    quality: 95,
                    subsampling: Subsampling::Full,
                },
            );
        });
    });
    c.bench_function("color/srgb-to-working-2mp", |b| {
        b.iter(|| to_working(black_box(&image), &SourceProfile::AssumedSrgb).unwrap());
    });

    let truth = render(SceneKind::Edges, 512, 384, 1);
    let config = StackConfig::default();
    c.bench_function("lab/defocus-512x384", |b| {
        b.iter(|| defocus(black_box(&truth), 0.3, config.max_blur, config.layers));
    });
    let small = scene(1024, 1024);
    let other = render(SceneKind::Hairs, 1024, 1024, 2).sharp;
    c.bench_function("lab/ssim-1mp", |b| {
        b.iter(|| ssim(black_box(&small), black_box(&other)));
    });

    align_benches(c, &image, &small);
    fuse_benches(c, &image);
}

/// The fusion methods on two 2-megapixel frames (sharp and blurred), from
/// the first frame to the result.
fn fuse_benches(c: &mut Criterion, sharp: &Image) {
    let (w, h) = (sharp.width(), sharp.height());
    let soft = Image::from_planes(
        w,
        h,
        sharp
            .planes()
            .iter()
            .map(|plane| gaussian_blur(plane, w, h, 2.0, None))
            .collect(),
    )
    .unwrap();
    let frames = [sharp, &soft];
    let settings = Settings::default();
    c.bench_function("fuse/weighted-2mp", |b| {
        b.iter(|| {
            let mut fusion = WeightedFusion::new(w, h, 3, settings.weighted);
            for frame in frames {
                fusion.add(black_box(frame), None);
            }
            fusion.finish()
        });
    });
    c.bench_function("fuse/pyramid-2mp", |b| {
        b.iter(|| {
            let mut fusion = PyramidFusion::new(w, h, 3, settings.pyramid);
            for frame in frames {
                fusion.add(black_box(frame), None);
            }
            fusion.finish()
        });
    });
    c.bench_function("fuse/depthmap-2mp", |b| {
        b.iter(|| {
            let mut fusion = DepthMapFusion::new(w, h, 3, settings.depth_map);
            for (k, frame) in frames.into_iter().enumerate() {
                fusion.observe(k, black_box(frame), None);
            }
            fusion.plan();
            for (k, frame) in frames.into_iter().enumerate() {
                fusion.compose(k, frame, None);
            }
            fusion.finish()
        });
    });
}

/// The hot paths of frame alignment.
fn align_benches(c: &mut Criterion, image: &Image, small: &Image) {
    let moved = Similarity {
        dx: 1.3,
        dy: -0.7,
        rotation_degrees: 0.1,
        scale: 1.002,
    };
    let reference = Plane::luminance(small);
    let frame = Plane::luminance(&warp(small, &moved, &[]));
    let (patch, shifted) = (reference.shrink(2), frame.shrink(2));
    c.bench_function("align/phase-correlation-512", |b| {
        b.iter(|| phase_correlation(black_box(&patch), black_box(&shifted)));
    });
    c.bench_function("align/ecc-similarity-1mp", |b| {
        b.iter(|| {
            refine(
                black_box(&reference),
                black_box(&frame),
                Transform::IDENTITY,
                &EccOptions::default(),
            )
        });
    });
    let alignment = FrameAlignment {
        transform: Transform::similarity(0.1, 1.002, (959.5, 539.5), (1.3, -0.7)),
        ..FrameAlignment::reference(0, 3)
    };
    c.bench_function("align/warp-bicubic-2mp", |b| {
        b.iter(|| warp_frame(black_box(image).clone(), &alignment, Interpolation::Bicubic));
    });
}

criterion_group!(engine, benches);
criterion_main!(engine);
