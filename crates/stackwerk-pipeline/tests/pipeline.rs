//! The pipeline on self-made files: import, stacking with every method,
//! cancellation in every stage, previews and export.

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use stackwerk_align::{AlignOptions, Interpolation, OrderMode};
use stackwerk_color::{ColorSpace, OutputProfile};
use stackwerk_core::Image;
use stackwerk_fuse::{Method, Settings};
use stackwerk_io::{
    DecodeOptions, OutputFormat, OutputMetadata, SampleDepth, TiffCompression, read, write,
};
use stackwerk_lab::{SceneKind, StackConfig, generate, render};
use stackwerk_pipeline::{
    ExportRequest, Observer, PipelineError, Silent, StackRequest, Stage, align, expand, export,
    export_depth, import, is_supported, preview, stack,
};

const TIFF: OutputFormat = OutputFormat::Tiff {
    depth: SampleDepth::Uint16,
    compression: TiffCompression::Deflate,
};

/// A small synthetic stack written as 16-bit TIFF files.
fn stack_files(dir: &Path, frames: usize) -> Vec<PathBuf> {
    let truth = render(SceneKind::Edges, 160, 120, 3);
    generate(
        &truth,
        &StackConfig {
            frames,
            ..StackConfig::default()
        },
    )
    .frames
    .iter()
    .enumerate()
    .map(|(i, frame)| {
        let path = dir.join(format!("frame{i}.tif"));
        write(&path, frame, TIFF, &OutputMetadata::default()).unwrap();
        path
    })
    .collect()
}

fn request(inputs: Vec<PathBuf>, method: Method, depth_map: bool) -> StackRequest {
    StackRequest {
        inputs,
        alignment: AlignOptions::default(),
        interpolation: Interpolation::Bicubic,
        fusion: Settings {
            method,
            ..Settings::default()
        },
        depth_map,
        crop: true,
        decode: DecodeOptions::default(),
    }
}

/// Records progress and cancels after a number of reports.
struct Recorder {
    events: Mutex<Vec<(Stage, usize, usize)>>,
    stop_after: usize,
}

impl Recorder {
    fn new(stop_after: usize) -> Self {
        Self {
            events: Mutex::new(Vec::new()),
            stop_after,
        }
    }
}

impl Observer for Recorder {
    fn progress(&self, stage: Stage, done: usize, total: usize) {
        self.events.lock().unwrap().push((stage, done, total));
    }

    fn cancelled(&self) -> bool {
        self.events.lock().unwrap().len() >= self.stop_after
    }
}

#[test]
fn imports_files_and_folders() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 2);
    std::fs::write(dir.path().join("notes.txt"), "not an image").unwrap();
    std::fs::create_dir(dir.path().join("sub.tif")).unwrap();
    assert!(is_supported(Path::new("a.ARW")) && is_supported(Path::new("a.JPG")));
    assert!(!is_supported(Path::new("a.txt")) && !is_supported(Path::new("noextension")));
    let found = expand(&[
        dir.path().to_path_buf(),
        dir.path().join("notes.txt"),
        files[0].clone(),
    ]);
    assert_eq!(
        found,
        vec![files[0].clone(), files[1].clone(), files[0].clone()]
    );
    assert_eq!(
        expand(&[dir.path().join("missing")]),
        [] as [std::path::PathBuf; 0]
    );
    let recorder = Recorder::new(usize::MAX);
    let frames = import(&[dir.path().to_path_buf()], 64, &recorder).unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(
        (frames[0].width, frames[0].height, frames[0].format),
        (160, 120, "TIFF")
    );
    assert_eq!(frames[0].focus_distance, None);
    assert_eq!(&frames[0].thumbnail[..2], &[0xFF, 0xD8]);
    assert_eq!(
        recorder.events.lock().unwrap().last(),
        Some(&(Stage::Import, 2, 2))
    );
    assert!(matches!(
        import(&files, 64, &Recorder::new(0)),
        Err(PipelineError::Cancelled)
    ));
}

#[test]
fn stacks_with_every_method() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    for (method, depth_map) in [
        (Method::DepthMap, false),
        (Method::Pyramid, true),
        (Method::Weighted, false),
    ] {
        let recorder = Recorder::new(usize::MAX);
        let result = stack(&request(files.clone(), method, depth_map), &recorder).unwrap();
        let crop = result.alignment.crop.unwrap();
        assert_eq!(
            (result.image.width(), result.image.height()),
            (crop.width, crop.height)
        );
        assert_eq!(
            result.depth.is_some(),
            method == Method::DepthMap || depth_map,
            "{method:?}"
        );
        assert_eq!(result.method, method);
        let stages: Vec<Stage> = recorder
            .events
            .lock()
            .unwrap()
            .iter()
            .map(|e| e.0)
            .collect();
        assert!(
            stages.contains(&Stage::Order)
                && stages.contains(&Stage::Align)
                && stages.contains(&Stage::Fuse)
        );
        assert_eq!(stages.contains(&Stage::Compose), method == Method::DepthMap);
    }
    let uncropped = stack(
        &StackRequest {
            crop: false,
            ..request(files, Method::Weighted, false)
        },
        &Silent,
    )
    .unwrap();
    assert_eq!(uncropped.image.width(), 160);
}

#[test]
fn every_stage_can_be_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    // Order (3 reports), align (3), fuse (3), compose (3).
    for stop_after in [0, 3, 4, 6, 7, 9, 10] {
        let outcome = stack(
            &request(files.clone(), Method::DepthMap, false),
            &Recorder::new(stop_after),
        );
        assert!(
            matches!(outcome, Err(PipelineError::Cancelled)),
            "{stop_after}"
        );
    }
}

#[test]
fn alignment_errors() {
    assert!(matches!(
        align(
            &[],
            &AlignOptions::default(),
            DecodeOptions::default(),
            &Silent
        ),
        Err(PipelineError::Invalid(_))
    ));
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 2);
    let manual = AlignOptions {
        order: OrderMode::Manual(vec![0, 0]),
        ..AlignOptions::default()
    };
    assert!(matches!(
        align(&files, &manual, DecodeOptions::default(), &Silent),
        Err(PipelineError::Align(_))
    ));
    let small = dir.path().join("small.tif");
    write(
        &small,
        &Image::from_planes(8, 8, vec![vec![0.5; 64]; 3]).unwrap(),
        TIFF,
        &OutputMetadata::default(),
    )
    .unwrap();
    let given = AlignOptions {
        order: OrderMode::AsGiven,
        ..AlignOptions::default()
    };
    assert!(matches!(
        align(
            &[files[0].clone(), small],
            &given,
            DecodeOptions::default(),
            &Silent
        ),
        Err(PipelineError::Align(_))
    ));
    let missing = [dir.path().join("missing.tif")];
    assert!(matches!(
        align(&missing, &given, DecodeOptions::default(), &Silent),
        Err(PipelineError::Io(_))
    ));
}

#[test]
fn previews_and_exports() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 2);
    let result = stack(&request(files, Method::DepthMap, false), &Silent).unwrap();
    let small = preview(&result.image, 40).unwrap();
    let decoded = stackwerk_io::decode(&small).unwrap().image;
    assert!(decoded.width() <= 40 && decoded.height() <= 40);
    assert_eq!(
        stackwerk_io::decode(&preview(&result.image, 4000).unwrap())
            .unwrap()
            .image
            .width(),
        result.image.width()
    );
    for (name, format) in [
        ("out.tif", TIFF),
        (
            "out.dng",
            OutputFormat::Dng {
                depth: SampleDepth::Uint16,
            },
        ),
    ] {
        let path = dir.path().join(name);
        let request = ExportRequest {
            path: path.clone(),
            format,
            profile: OutputProfile::Space(ColorSpace::DisplayP3),
            strip_personal: true,
        };
        export(&result, &request).unwrap();
        assert_eq!(read(&path).unwrap().image.width(), result.image.width());
    }
    for name in ["depth.png", "depth.tif"] {
        export_depth(result.depth.as_ref().unwrap(), &dir.path().join(name)).unwrap();
        assert_eq!(read(&dir.path().join(name)).unwrap().image.channels(), 1);
    }
    let gray = stackwerk_pipeline::StackResult {
        image: result.depth.clone().unwrap(),
        ..result
    };
    let request = ExportRequest {
        path: dir.path().join("gray.dng"),
        format: OutputFormat::Dng {
            depth: SampleDepth::Uint16,
        },
        profile: OutputProfile::Space(ColorSpace::Srgb),
        strip_personal: false,
    };
    assert!(matches!(
        export(&gray, &request),
        Err(PipelineError::Invalid(_))
    ));
}
