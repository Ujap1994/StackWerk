//! The pipeline on self-made files: import, stacking with every method,
//! cancellation in every stage, previews and export.

#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use stackwerk_align::{AlignOptions, Interpolation, OrderMode};
use stackwerk_color::{ColorSpace, OutputProfile};
use stackwerk_core::Image;
use stackwerk_fuse::{Method, Settings};
use stackwerk_io::{
    DecodeOptions, OutputFormat, OutputMetadata, SampleDepth, TiffCompression, read, write,
};
use stackwerk_lab::{SceneKind, StackConfig, generate, render};
use stackwerk_pipeline::{
    DEFAULT_MEMORY_BUDGET, ExportRequest, FrameCache, HISTORY_LIMIT, History, Observer,
    PipelineError, Silent, StackRequest, Stage, align, expand, export, export_depth, import,
    is_supported, preview, stack,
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
        memory_budget: DEFAULT_MEMORY_BUDGET,
        proxies: false,
        known_alignment: None,
        cache: None,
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
    assert_eq!(expand(&[dir.path().join("missing")]), [] as [PathBuf; 0]);
    let recorder = Recorder::new(usize::MAX);
    let frames = import(&[dir.path().to_path_buf()], 64, 1 << 30, &recorder).unwrap();
    assert_eq!(frames.len(), 2);
    assert!(frames.iter().all(|f| f.sharpness > 0.0));
    assert_eq!(
        import(&[dir.path().join("missing")], 64, 1 << 30, &recorder).unwrap(),
        []
    );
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
        import(&files, 64, 1 << 30, &Recorder::new(0)),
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
        assert!(stages.contains(&Stage::Order));
        assert!(stages.contains(&Stage::Fuse));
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
    // Order (3 reports), align and fuse (3), compose (3); with frames decoded
    // ahead and without.
    for memory_budget in [DEFAULT_MEMORY_BUDGET, 0] {
        for stop_after in [0, 2, 3, 5, 6, 8] {
            let outcome = stack(
                &StackRequest {
                    memory_budget,
                    ..request(files.clone(), Method::DepthMap, false)
                },
                &Recorder::new(stop_after),
            );
            assert!(
                matches!(outcome, Err(PipelineError::Cancelled)),
                "{memory_budget} {stop_after}"
            );
        }
    }
}

#[test]
fn the_memory_budget_changes_the_speed_not_the_result() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 4);
    for method in [Method::DepthMap, Method::Pyramid] {
        let ample = stack(&request(files.clone(), method, true), &Silent).unwrap();
        let tiny = stack(
            &StackRequest {
                memory_budget: 0,
                ..request(files.clone(), method, true)
            },
            &Silent,
        )
        .unwrap();
        assert_eq!(ample.image, tiny.image, "{method:?}");
        assert_eq!(ample.depth, tiny.depth, "{method:?}");
    }
}

#[test]
fn proxies_preview_every_method_and_alignments_carry_over() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 4);
    let first = stack(
        &StackRequest {
            proxies: true,
            ..request(files.clone(), Method::Pyramid, false)
        },
        &Silent,
    )
    .unwrap();
    let proxies = first.proxies.as_ref().unwrap();
    // Small frames need no reduction.
    assert_eq!(proxies.factor(), 1);
    assert_eq!(proxies.size(), (160, 120));
    for method in [Method::DepthMap, Method::Pyramid, Method::Weighted] {
        let settings = Settings {
            method,
            ..Settings::default()
        };
        let with_depth = method == Method::Weighted;
        let (image, depth) = proxies.fuse(&settings, with_depth, true);
        assert_eq!(
            (image.width(), image.height()),
            (first.image.width(), first.image.height()),
            "{method:?}"
        );
        assert_eq!(depth.is_some(), method != Method::Pyramid, "{method:?}");
    }
    let (uncropped, _) = proxies.fuse(&Settings::default(), false, false);
    assert_eq!(uncropped.width(), 160);
    // The depth map alone: the same as the one of the Depth Map method.
    let settings = Settings {
        method: Method::DepthMap,
        ..Settings::default()
    };
    assert_eq!(
        Some(proxies.depth(&settings, true)),
        proxies.fuse(&settings, false, true).1
    );
    assert_eq!(proxies.depth(&settings, false).width(), 160);
    assert_eq!(proxies.count(), 4);
    // The known alignment gives the same result without ordering and aligning.
    let recorder = Recorder::new(usize::MAX);
    let again = stack(
        &StackRequest {
            known_alignment: Some(first.alignment.clone()),
            ..request(files, Method::Pyramid, false)
        },
        &recorder,
    )
    .unwrap();
    assert_eq!(again.image, first.image);
    assert_eq!(again.alignment, first.alignment);
    assert!(again.proxies.is_none());
    let stages: Vec<Stage> = recorder
        .events
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.0)
        .collect();
    assert!(!stages.contains(&Stage::Order));
}

#[test]
fn a_frame_cache_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let plain = stack(&request(files.clone(), Method::DepthMap, false), &Silent).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let cache = Arc::new(FrameCache::new(scratch.path(), 1 << 30));
    let cached = stack(
        &StackRequest {
            cache: Some(Arc::clone(&cache)),
            ..request(files, Method::DepthMap, false)
        },
        &Silent,
    )
    .unwrap();
    assert_eq!(cached.image, plain.image);
    // Every frame was stored for the second pass.
    let stored: usize = std::fs::read_dir(scratch.path())
        .unwrap()
        .flatten()
        .map(|entry| std::fs::read_dir(entry.path()).unwrap().count())
        .sum();
    assert_eq!(stored, 3);
    drop(cache);
    assert_eq!(std::fs::read_dir(scratch.path()).unwrap().count(), 0);
}

/// Deletes a frame once the frames are in order.
struct Remover(PathBuf);

impl Observer for Remover {
    fn progress(&self, stage: Stage, done: usize, total: usize) {
        if stage == Stage::Order && done == total {
            std::fs::remove_file(&self.0).unwrap();
        }
    }
}

#[test]
fn a_frame_lost_after_ordering_fails_the_stack() {
    for memory_budget in [DEFAULT_MEMORY_BUDGET, 0] {
        let dir = tempfile::tempdir().unwrap();
        let files = stack_files(dir.path(), 3);
        let outcome = stack(
            &StackRequest {
                memory_budget,
                ..request(files.clone(), Method::Weighted, false)
            },
            &Remover(files[1].clone()),
        );
        assert!(
            matches!(outcome, Err(PipelineError::Io(_))),
            "{memory_budget}"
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
    // A later frame is read in parallel with others.
    assert!(matches!(
        align(
            &[files[0].clone(), missing[0].clone()],
            &given,
            DecodeOptions::default(),
            &Silent
        ),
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

#[test]
fn keeps_a_history_of_results_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let with_depth = stack(&request(files.clone(), Method::DepthMap, false), &Silent).unwrap();
    let without = stack(&request(files, Method::Weighted, false), &Silent).unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let cache = Arc::new(FrameCache::new(scratch.path(), 0));
    let mut history = History::default();
    assert!(history.get(None, &cache).is_none());
    let first = history.add(with_depth.clone(), 1, &cache);
    let second = history.add(without.clone(), 2, &cache);
    assert_eq!(history.ids(), [first, second]);
    assert_eq!(history.stack_of(first), Some(1));
    assert_eq!(history.stack_of(99), None);
    // The newest is in memory; the first comes back from disk, depth and all.
    let (newest, stack_id) = history.get(None, &cache).unwrap();
    assert_eq!((&newest.image, stack_id), (&without.image, 2));
    let (back, _) = history.get(Some(first), &cache).unwrap();
    assert_eq!(back.image, with_depth.image);
    assert_eq!(back.depth, with_depth.depth);
    assert_eq!(back.info, with_depth.info);
    assert!(back.proxies.is_none());
    assert!(history.get(Some(99), &cache).is_none());
    // Only the newest results are kept.
    for _ in 0..HISTORY_LIMIT {
        history.add(without.clone(), 2, &cache);
    }
    assert_eq!(history.ids().len(), HISTORY_LIMIT);
    assert!(!history.ids().contains(&first));
    assert!(history.remove(second + 1));
    assert!(!history.remove(second + 1));
    // A result whose files are gone is removed when it is asked for.
    let oldest = history.ids()[0];
    let newest = *history.ids().last().unwrap();
    history.get(Some(newest), &cache).unwrap();
    for entry in std::fs::read_dir(scratch.path()).unwrap().flatten() {
        std::fs::remove_dir_all(entry.path()).unwrap();
    }
    assert!(history.get(Some(oldest), &cache).is_none());
    assert!(!history.ids().contains(&oldest));
    // A result that cannot be stored is dropped when it leaves memory.
    let file = scratch.path().join("file");
    std::fs::write(&file, b"").unwrap();
    let blocked = Arc::new(FrameCache::new(&file, 0));
    let mut lost = History::default();
    let id = lost.add(without.clone(), 1, &blocked);
    lost.unload(&blocked);
    assert!(lost.get(Some(id), &blocked).is_none());
    assert_eq!(lost.ids(), [] as [u32; 0]);
    // The depth map of a result may be lost on its own.
    let mut partial = History::default();
    let id = partial.add(with_depth, 1, &cache);
    partial.unload(&cache);
    let depth = std::fs::read_dir(scratch.path())
        .unwrap()
        .flatten()
        .filter(|d| d.path().is_dir())
        .flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten())
        .find(|f| f.file_name().to_string_lossy().contains("depth"))
        .unwrap();
    std::fs::remove_file(depth.path()).unwrap();
    assert!(partial.get(Some(id), &cache).is_none());
}
