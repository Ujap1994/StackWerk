//! Runs every command of the `stackwerk` tool on self-made files.

// Test helpers: failures should panic loudly; test images are tiny.
#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::too_many_lines
)]

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use stackwerk_cli::{EXIT_FAILURE, EXIT_USAGE, run};
use stackwerk_core::Image;
use stackwerk_io::{OutputFormat, OutputMetadata, SampleDepth, TiffCompression, read, write};

struct BrokenPipe;

impl Write for BrokenPipe {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn args(list: &[&str]) -> Vec<OsString> {
    std::iter::once("stackwerk")
        .chain(list.iter().copied())
        .map(OsString::from)
        .collect()
}

fn stackwerk(list: &[&str]) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args(list), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn gradient(width: usize, height: usize, channels: usize) -> Image {
    let planes = (0..channels)
        .map(|c| {
            (0..width * height)
                .map(|i| ((i % width) as f32 / width as f32 + 0.1 * c as f32).min(1.0))
                .collect()
        })
        .collect();
    Image::from_planes(width, height, planes).unwrap()
}

fn fixtures(dir: &Path) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let png = dir.join("input.png");
    write(
        &png,
        &gradient(40, 24, 3),
        OutputFormat::Png {
            depth: SampleDepth::Uint16,
        },
        &OutputMetadata::default(),
    )
    .unwrap();
    let tagged = dir.join("tagged.png");
    let metadata = OutputMetadata {
        icc_profile: Some(stackwerk_color::ColorSpace::DisplayP3.icc(false)),
        ..OutputMetadata::default()
    };
    write(
        &tagged,
        &gradient(16, 16, 3),
        OutputFormat::Png {
            depth: SampleDepth::Uint8,
        },
        &metadata,
    )
    .unwrap();
    let gray = dir.join("gray.png");
    write(
        &gray,
        &gradient(16, 16, 1),
        OutputFormat::Png {
            depth: SampleDepth::Uint8,
        },
        &OutputMetadata::default(),
    )
    .unwrap();
    let dng = dir.join("raw.dng");
    let camera = stackwerk_io::RawMetadata {
        make: "Brand".into(),
        model: "Body".into(),
        lens: "Macro".into(),
        iso: 100.0,
        shutter: 0.004,
        aperture: 8.0,
        focal_length: 105.0,
        timestamp: 0,
    };
    let raw_meta = OutputMetadata {
        camera: Some(camera),
        ..OutputMetadata::default()
    };
    write(
        &dng,
        &Image::from_planes(48, 32, vec![vec![0.2; 48 * 32]; 3]).unwrap(),
        OutputFormat::Dng {
            depth: SampleDepth::Uint16,
        },
        &raw_meta,
    )
    .unwrap();
    (png, tagged, gray, dng)
}

#[test]
fn version_help_and_usage_errors() {
    let (code, out, err) = stackwerk(&["--version"]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, format!("stackwerk {}\n", env!("CARGO_PKG_VERSION")));
    let (code, out, _) = stackwerk(&["--help"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("convert") && out.contains("benchmark"),
        "{out}"
    );
    for list in [
        &[][..],
        &["bogus"],
        &["info", "--nope"],
        &["convert", "a.png"],
        &["convert", "a", "b", "--quality", "101"],
    ] {
        let (code, out, err) = stackwerk(list);
        assert_eq!(code, EXIT_USAGE, "{list:?}");
        assert_eq!(out, "");
        assert!(err.contains("Usage") || err.contains("error"), "{err}");
    }
}

#[test]
fn describes_the_engine() {
    let (code, out, _) = stackwerk(&["info"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("StackWerk Engine ") && out.contains("LibRaw:   0.22"),
        "{out}"
    );
    let (code, out, _) = stackwerk(&["info", "--json"]);
    assert_eq!(code, 0);
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["version"], stackwerk_core::VERSION);
}

#[test]
fn describes_files() {
    let dir = tempfile::tempdir().unwrap();
    let (png, tagged, _, dng) = fixtures(dir.path());
    let (code, out, _) = stackwerk(&[
        "info",
        png.to_str().unwrap(),
        tagged.to_str().unwrap(),
        dng.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    assert!(
        out.contains("Format:      PNG (16 bit, 3 channels)"),
        "{out}"
    );
    assert!(out.contains("Color:       assumed sRGB"));
    assert!(out.contains("Color:       embedded ICC profile"));
    assert!(out.contains("Color:       linear Rec. 2020"));
    assert!(out.contains("Camera:      Brand Body"), "{out}");
    let (code, out, _) = stackwerk(&["info", "--json", dng.to_str().unwrap()]);
    assert_eq!(code, 0);
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value[0]["format"], "RAW");
    assert_eq!(value[0]["camera"]["make"], "Brand");
    let (code, _, err) = stackwerk(&["info", dir.path().join("missing.png").to_str().unwrap()]);
    assert_eq!(code, EXIT_FAILURE);
    assert!(err.starts_with("stackwerk: cannot read"), "{err}");
}

#[test]
fn converts_between_formats_and_color_spaces() {
    let dir = tempfile::tempdir().unwrap();
    let (png, tagged, gray, dng) = fixtures(dir.path());
    let output = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    let cases: Vec<(String, Vec<&str>)> = vec![
        (output("a.tif"), vec![]),
        (
            output("b.tif"),
            vec![
                "--depth",
                "32",
                "--compression",
                "lzw",
                "--color-space",
                "linear-rec2020",
            ],
        ),
        (
            output("c.tif"),
            vec![
                "--depth",
                "8",
                "--compression",
                "none",
                "--color-space",
                "prophoto",
            ],
        ),
        (output("d.png"), vec!["--color-space", "display-p3"]),
        (
            output("e.jpg"),
            vec![
                "--quality",
                "80",
                "--subsampling",
                "420",
                "--color-space",
                "adobe-rgb-compatible",
            ],
        ),
        (
            output("f.jpeg"),
            vec!["--subsampling", "422", "--strip-personal"],
        ),
        (output("g.dng"), vec!["--depth", "32"]),
        (output("i.jpg"), vec![]),
        (
            output("h.bin"),
            vec!["--format", "png", "--color-space", "source"],
        ),
    ];
    for (target, extra) in &cases {
        let mut list = vec!["convert", png.to_str().unwrap(), target.as_str()];
        list.extend(extra);
        let (code, out, err) = stackwerk(&list);
        assert_eq!((code, err.as_str()), (0, ""), "{target}");
        assert!(out.starts_with("Wrote "), "{out}");
        let decoded = read(Path::new(target)).unwrap();
        assert_eq!(
            (decoded.image.width(), decoded.image.height()),
            (40, 24),
            "{target}"
        );
    }
    // The source profile of a tagged file is kept.
    let kept = output("kept.png");
    assert_eq!(
        stackwerk(&[
            "convert",
            tagged.to_str().unwrap(),
            &kept,
            "--color-space",
            "source"
        ])
        .0,
        0
    );
    assert!(read(Path::new(&kept)).unwrap().info.icc_profile.is_some());
    // RAW input with RAW options.
    let from_raw = output("raw.tif");
    assert_eq!(
        stackwerk(&[
            "convert",
            dng.to_str().unwrap(),
            &from_raw,
            "--half-size",
            "--demosaic",
            "vng"
        ])
        .0,
        0
    );
    assert_eq!(read(Path::new(&from_raw)).unwrap().image.width(), 48);
    for demosaic in ["linear", "ppg", "ahd", "dcb", "dht", "aahd"] {
        assert_eq!(
            stackwerk(&[
                "convert",
                dng.to_str().unwrap(),
                &from_raw,
                "--demosaic",
                demosaic
            ])
            .0,
            0,
            "{demosaic}"
        );
    }
    // Gray images cannot become DNG; unknown extensions need --format.
    let (code, _, err) = stackwerk(&["convert", gray.to_str().unwrap(), &output("gray.dng")]);
    assert_eq!(code, EXIT_USAGE);
    assert!(err.contains("DNG output needs a color image"), "{err}");
    let (code, _, err) = stackwerk(&["convert", png.to_str().unwrap(), &output("x.bmp")]);
    assert_eq!(code, EXIT_USAGE);
    assert!(err.contains("use --format"), "{err}");
    // Color errors and missing inputs fail.
    let (code, _, _) = stackwerk(&["convert", output("missing.png").as_str(), &output("y.tif")]);
    assert_eq!(code, EXIT_FAILURE);
}

#[test]
fn color_errors_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let broken = dir.path().join("broken.png");
    let metadata = OutputMetadata {
        icc_profile: Some(b"not a profile".to_vec()),
        ..OutputMetadata::default()
    };
    write(
        &broken,
        &gradient(8, 8, 3),
        OutputFormat::Png {
            depth: SampleDepth::Uint8,
        },
        &metadata,
    )
    .unwrap();
    let (code, _, err) = stackwerk(&[
        "convert",
        broken.to_str().unwrap(),
        dir.path().join("o.tif").to_str().unwrap(),
    ]);
    assert_eq!(code, EXIT_FAILURE);
    assert!(err.contains("unusable color profile"), "{err}");
}

#[test]
fn benchmarks_decoding() {
    let dir = tempfile::tempdir().unwrap();
    let (_, _, _, dng) = fixtures(dir.path());
    let (code, out, _) = stackwerk(&["benchmark", "decode", dir.path().to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(
        out.contains("4 files in") && out.contains("peak memory"),
        "{out}"
    );
    let (code, out, _) = stackwerk(&[
        "benchmark",
        "decode",
        "--json",
        "--half-size",
        dng.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    let value: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["files"], 1);
    // A linear (already demosaiced) DNG keeps its size in half-size mode.
    assert_eq!(value["results"][0]["width"], 48);
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(
        stackwerk(&["benchmark", "decode", empty.path().to_str().unwrap()]).0,
        EXIT_USAGE
    );
    let broken = dir.path().join("broken.tif");
    std::fs::write(&broken, b"II*\0nonsense").unwrap();
    assert_eq!(
        stackwerk(&["benchmark", "decode", broken.to_str().unwrap()]).0,
        EXIT_FAILURE
    );
}

#[test]
fn write_errors_fail_the_command() {
    let mut err = Vec::new();
    let code = run(&args(&["info"]), &mut BrokenPipe, &mut err);
    assert_eq!(code, EXIT_FAILURE);
    assert_eq!(String::from_utf8(err).unwrap(), "stackwerk: pipe closed\n");
    assert!(BrokenPipe.flush().is_ok());
}

#[test]
fn the_binary_runs_and_reports_memory() {
    let output = Command::new(env!("CARGO_BIN_EXE_stackwerk"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("stackwerk {}\n", env!("CARGO_PKG_VERSION"))
    );
    let output = Command::new(env!("CARGO_BIN_EXE_stackwerk"))
        .arg("bogus")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));

    let dir = tempfile::tempdir().unwrap();
    let (png, _, _, _) = fixtures(dir.path());
    let output = Command::new(env!("CARGO_BIN_EXE_stackwerk"))
        .args(["benchmark", "decode", "--json"])
        .arg(&png)
        .output()
        .unwrap();
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(value["peakMegabytes"].as_f64().unwrap() > 0.0);
}

/// A small synthetic stack (shared detail in all color channels) written as
/// 16-bit TIFF files.
fn stack_files(dir: &Path, frames: usize) -> Vec<String> {
    use stackwerk_lab::{SceneKind, StackConfig, generate, render};
    let truth = render(SceneKind::Edges, 192, 144, 3);
    let stack = generate(
        &truth,
        &StackConfig {
            frames,
            ..StackConfig::default()
        },
    );
    stack
        .frames
        .iter()
        .enumerate()
        .map(|(i, frame)| {
            let path = dir.join(format!("frame{i}.tif"));
            let format = OutputFormat::Tiff {
                depth: SampleDepth::Uint16,
                compression: TiffCompression::Deflate,
            };
            write(&path, frame, format, &OutputMetadata::default()).unwrap();
            path.to_str().unwrap().to_owned()
        })
        .collect()
}

fn align_args<'a>(files: &'a [String], extra: &[&'a str]) -> Vec<&'a str> {
    let mut list = vec!["align"];
    list.extend(files.iter().map(String::as_str));
    list.extend_from_slice(extra);
    list
}

#[test]
fn aligns_a_stack() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 4);
    let aligned = dir.path().join("aligned");
    let report = dir.path().join("report.json");
    let mask = dir.path().join("mask.png");
    let extra = [
        "--output",
        aligned.to_str().unwrap(),
        "--report",
        report.to_str().unwrap(),
        "--mask",
        mask.to_str().unwrap(),
    ];
    let (code, out, err) = stackwerk(&align_args(&files, &extra));
    assert_eq!(code, 0, "{err}");
    assert!(
        out.contains("Order: as given") && out.contains("Common area:"),
        "{out}"
    );
    assert_eq!(std::fs::read_dir(&aligned).unwrap().count(), 4);
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&report).unwrap()).unwrap();
    assert_eq!(json["frames"].as_array().unwrap().len(), 4);
    assert_eq!(json["reference"], "frame2.tif");
    assert!(
        json["frames"][0]["chromaticAberration"].is_object(),
        "{json}"
    );
    let first = read(&aligned.join("001-frame0.tif")).unwrap();
    assert_eq!(
        first.image.width() as u64,
        json["crop"]["width"].as_u64().unwrap()
    );
    assert_eq!(read(&mask).unwrap().image.width(), 192);
}

#[test]
fn align_options_and_border_modes() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let filled = dir.path().join("filled");
    let extra = [
        "--output",
        filled.to_str().unwrap(),
        "--borders",
        "fill",
        "--interpolation",
        "lanczos3",
        "--depth",
        "32",
        "--compression",
        "none",
        "--color-space",
        "linear-rec2020",
        "--strip-personal",
        "--manual-order",
        "2,1,3",
        "--model",
        "translation",
    ];
    let (code, out, err) = stackwerk(&align_args(&files, &extra));
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Order: manual"), "{out}");
    let middle = read(&filled.join("002-frame0.tif")).unwrap();
    assert_eq!((middle.image.width(), middle.image.height()), (192, 144));
    // Without an output directory only the summary is made.
    let extra = [
        "--borders",
        "keep",
        "--no-exposure",
        "--no-chromatic-aberration",
        "--strategy",
        "chained",
    ];
    let (code, out, err) = stackwerk(&align_args(&files, &extra));
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("chained") && !out.contains("Wrote"), "{out}");
}

#[test]
fn align_errors() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let (code, _, err) = stackwerk(&align_args(&files, &["--manual-order", "1,1,2"]));
    assert_eq!(
        (code, err.contains("invalid frame order")),
        (EXIT_USAGE, true),
        "{err}"
    );
    let small = dir.path().join("small.tif");
    write(
        &small,
        &gradient(40, 30, 3),
        OutputFormat::Tiff {
            depth: SampleDepth::Uint16,
            compression: TiffCompression::Deflate,
        },
        &OutputMetadata::default(),
    )
    .unwrap();
    let mixed = vec![files[0].clone(), small.to_str().unwrap().to_owned()];
    let (code, _, err) = stackwerk(&align_args(&mixed, &["--order", "given"]));
    assert_eq!(code, EXIT_FAILURE, "{err}");
    assert!(err.contains("reference is"), "{err}");
    let (code, _, _) = stackwerk(&["align", "missing.tif"]);
    assert_eq!(code, EXIT_FAILURE);
}

#[test]
fn stacks_with_every_method() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    for (method, depth) in [
        ("depthmap", "depth.png"),
        ("pyramid", "depth.tif"),
        ("weighted", ""),
    ] {
        let result = dir.path().join(format!("{method}.tif"));
        let depth_path = dir.path().join(depth);
        let mut extra = vec!["--method", method, "-o", result.to_str().unwrap()];
        if !depth.is_empty() {
            extra.extend(["--depth-map", depth_path.to_str().unwrap()]);
        }
        let mut list = vec!["stack"];
        list.extend(files.iter().map(String::as_str));
        list.extend(extra);
        let (code, out, err) = stackwerk(&list);
        assert_eq!(code, 0, "{method}: {err}");
        assert!(out.contains(&format!("{method} of 3 frames")), "{out}");
        let image = read(&result).unwrap().image;
        assert!(
            image.width() <= 192 && image.width() > 150,
            "{}",
            image.width()
        );
        if !depth.is_empty() {
            let map = read(&depth_path).unwrap().image;
            assert_eq!((map.channels(), map.width()), (1, image.width()));
        }
    }
}

#[test]
fn stack_presets_and_formats() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let jpeg = dir.path().join("soft.jpg");
    let dng = dir.path().join("result.dng");
    let png = dir.path().join("result.png");
    let runs: [Vec<&str>; 3] = [
        vec![
            "--preset",
            "flowers",
            "--keep-borders",
            "-o",
            jpeg.to_str().unwrap(),
            "--quality",
            "90",
            "--subsampling",
            "420",
        ],
        vec![
            "--preset",
            "product",
            "-o",
            dng.to_str().unwrap(),
            "--memory",
            "0.5",
        ],
        vec![
            "--preset",
            "minerals",
            "-o",
            png.to_str().unwrap(),
            "--color-space",
            "linear-rec2020",
            "--depth",
            "8",
        ],
    ];
    for extra in runs {
        let mut list = vec!["stack"];
        list.extend(files.iter().map(String::as_str));
        list.extend(extra.iter().copied());
        let (code, _, err) = stackwerk(&list);
        assert_eq!(code, 0, "{extra:?}: {err}");
    }
    assert_eq!(read(&jpeg).unwrap().image.width(), 192);
    assert!(dng.exists() && png.exists());
}

#[test]
fn stack_errors() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 2);
    let (code, _, err) = stackwerk(&["stack", &files[0], &files[1], "-o", "result.bmp"]);
    assert_eq!(code, EXIT_USAGE, "{err}");
    for memory in ["0", "lots"] {
        let (code, _, err) = stackwerk(&[
            "stack", &files[0], &files[1], "-o", "out.tif", "--memory", memory,
        ]);
        assert_eq!(code, EXIT_USAGE, "{memory}: {err}");
        assert!(err.contains(memory), "{err}");
    }
    let gray: Vec<String> = (0..2)
        .map(|i| {
            let path = dir.path().join(format!("gray{i}.tif"));
            let format = OutputFormat::Tiff {
                depth: SampleDepth::Uint16,
                compression: TiffCompression::Deflate,
            };
            write(
                &path,
                &gradient(64, 48, 1),
                format,
                &OutputMetadata::default(),
            )
            .unwrap();
            path.to_str().unwrap().to_owned()
        })
        .collect();
    let dng = dir.path().join("gray.dng");
    let (code, _, err) = stackwerk(&[
        "stack",
        &gray[0],
        &gray[1],
        "--keep-borders",
        "-o",
        dng.to_str().unwrap(),
    ]);
    assert_eq!(code, EXIT_USAGE, "{err}");
    assert!(err.contains("DNG output needs a color image"), "{err}");
}

#[test]
fn writes_the_demo_stack() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("demo");
    let target_str = target.to_str().unwrap();
    let (code, out, err) = stackwerk(&[
        "demo", target_str, "--frames", "3", "--width", "96", "--height", "64",
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Wrote 3 frames"), "{out}");
    assert_eq!(
        read(&target.join("StackWerk Demo 03.tif"))
            .unwrap()
            .image
            .height(),
        64
    );
    let (code, _, _) = stackwerk(&["demo", target_str, "--frames", "1"]);
    assert_eq!(code, EXIT_USAGE);
}
