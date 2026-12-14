//! The job protocol of the desktop app, through its threads and polling.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use stackwerk_io::{OutputFormat, OutputMetadata, SampleDepth, TiffCompression, read, write};
use stackwerk_lab::{SceneKind, StackConfig, generate, render};
use stackwerk_pipeline::Jobs;

fn stack_files(dir: &Path, frames: usize) -> Vec<String> {
    let truth = render(SceneKind::Edges, 160, 120, 3);
    let format = OutputFormat::Tiff {
        depth: SampleDepth::Uint16,
        compression: TiffCompression::Deflate,
    };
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
        write(&path, frame, format, &OutputMetadata::default()).unwrap();
        path.to_str().unwrap().to_owned()
    })
    .collect()
}

/// Polls a job until it is done; returns all of its events.
fn finish(jobs: &Jobs, id: u32) -> Vec<Value> {
    let start = Instant::now();
    let mut events = Vec::new();
    loop {
        let reply: Value = serde_json::from_str(&jobs.poll(id)).unwrap();
        events.extend(reply["events"].as_array().unwrap().iter().cloned());
        if reply["done"].as_bool().unwrap() {
            return events;
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "job {id} did not finish"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn outcome(jobs: &Jobs, request: &Value) -> Value {
    let events = finish(jobs, jobs.start(&request.to_string()));
    events.last().unwrap().clone()
}

#[test]
fn import_render_export_and_tiles() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let jobs = Jobs::new();
    let id = jobs.start(&json!({ "method": "stack.import", "params": { "paths": [dir.path()], "thumbnailSize": 64 } }).to_string());
    let events = finish(&jobs, id);
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "progress" && e["stage"] == "import")
    );
    let frames = &events.last().unwrap()["result"]["frames"];
    assert_eq!(frames.as_array().unwrap().len(), 3);
    assert_eq!(frames[0]["name"], "frame0.tif");
    assert!(frames[0]["sharpness"].as_f64().unwrap() > 0.0);
    assert!(
        frames[0]["thumbnail"]
            .as_str()
            .unwrap()
            .starts_with("data:image/jpeg;base64,")
    );

    // Nothing rendered yet.
    let early = outcome(&jobs, &json!({ "method": "result.tile", "params": {} }));
    assert_eq!(early["error"]["code"], "invalidRequest");
    let early = outcome(&jobs, &json!({ "method": "result.histogram" }));
    assert_eq!(early["error"]["code"], "invalidRequest");

    let render = json!({ "method": "stack.render", "params": { "paths": files, "preset": "minerals", "previewSize": 100 } });
    let done = outcome(&jobs, &render);
    let result = &done["result"];
    assert_eq!(result["method"], "depthmap");
    assert_eq!(result["frames"].as_array().unwrap().len(), 3);
    let width = result["width"].as_u64().unwrap();

    let tif = dir.path().join("result.tif");
    let depth = dir.path().join("depth.png");
    let exported = outcome(
        &jobs,
        &json!({ "method": "stack.export", "params": { "path": tif, "depthMapPath": depth, "colorSpace": "display-p3", "stripPersonal": true } }),
    );
    assert_eq!(exported["result"]["path"], tif.to_str().unwrap());
    assert_eq!(read(&tif).unwrap().image.width() as u64, width);
    assert!(depth.exists());

    let tile = outcome(
        &jobs,
        &json!({ "method": "result.tile", "params": { "x": 10, "y": 5, "width": 40, "height": 30, "maxSize": 64 } }),
    );
    assert_eq!(
        (
            tile["result"]["width"].as_u64(),
            tile["result"]["height"].as_u64()
        ),
        (Some(40), Some(30))
    );
    let whole = outcome(
        &jobs,
        &json!({ "method": "result.tile", "params": { "x": 100_000 } }),
    );
    assert_eq!(whole["result"]["width"].as_u64(), Some(1));
    // Pixel-accurate tiles are PNG; clipped pixels can be marked.
    let exact = outcome(
        &jobs,
        &json!({ "method": "result.tile", "params": { "width": 20, "height": 20, "lossless": true, "clipping": true } }),
    );
    assert!(
        exact["result"]["image"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    let counts = outcome(&jobs, &json!({ "method": "result.histogram" }))["result"].clone();
    let height = result["height"].as_u64().unwrap();
    assert_eq!(counts["pixels"].as_u64(), Some(width * height));
    for channel in ["red", "green", "blue", "luminance"] {
        let bins = counts[channel].as_array().unwrap();
        assert_eq!(bins.len(), 256);
        let total: u64 = bins.iter().map(|b| b.as_u64().unwrap()).sum();
        assert_eq!(total, width * height, "{channel}");
    }
    assert!(counts["highlights"].as_u64().is_some() && counts["shadows"].as_u64().is_some());

    let bad_export = outcome(
        &jobs,
        &json!({ "method": "stack.export", "params": { "path": dir.path().join("x.bmp") } }),
    );
    assert_eq!(bad_export["error"]["code"], "invalidRequest");
    let gray = dir.path().join("x.jpg");
    let jpeg = outcome(
        &jobs,
        &json!({ "method": "stack.export", "params": { "path": gray, "quality": 80 } }),
    );
    assert_eq!(jpeg["result"]["depthMap"], Value::Null);
}

#[test]
fn previews_other_settings_and_keeps_the_alignment() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let jobs = Jobs::new();
    let preview = |params: Value| {
        outcome(
            &jobs,
            &json!({ "method": "stack.preview", "params": params }),
        )
    };
    // Nothing stacked yet, or settings that do not exist.
    assert_eq!(
        preview(json!({ "method": "weighted" }))["error"]["code"],
        "invalidRequest"
    );
    let depth = |params: Value| {
        outcome(
            &jobs,
            &json!({ "method": "result.depth", "params": params }),
        )
    };
    assert_eq!(depth(json!({}))["error"]["code"], "invalidRequest");
    // Frames are cached in the chosen scratch folder.
    let scratch = tempfile::tempdir().unwrap();
    let render = |paths: &[String]| {
        outcome(
            &jobs,
            &json!({ "method": "stack.render", "params": { "paths": paths, "method": "pyramid", "previewSize": 64, "scratchFolder": scratch.path() } }),
        )
    };
    let first = render(&files);
    let cached: Vec<String> = std::fs::read_dir(scratch.path())
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(cached.len(), 1);
    assert!(cached[0].starts_with("stackwerk-frames-"), "{cached:?}");
    let width = first["result"]["width"].as_u64().unwrap();
    for method in ["weighted", "depthmap", "pyramid"] {
        let shown = preview(json!({ "method": method, "previewSize": 64 }));
        assert_eq!(shown["result"]["method"], method);
        assert_eq!(shown["result"]["proxy"], true);
        assert_eq!(shown["result"]["width"].as_u64(), Some(width));
    }
    // The depth map: 16 bits per pixel, as Base64.
    let map = depth(json!({ "method": "depthmap" }));
    let (w, h) = (
        map["result"]["width"].as_u64().unwrap(),
        map["result"]["height"].as_u64().unwrap(),
    );
    assert_eq!((w, map["result"]["frames"].as_u64()), (width, Some(3)));
    let data = map["result"]["data"].as_str().unwrap();
    assert_eq!(data.len() as u64, (w * h * 2).div_ceil(3) * 4);
    let small = depth(json!({ "maxSize": 16, "crop": false }));
    assert_eq!(small["result"]["width"].as_u64(), Some(16));
    assert_eq!(
        depth(json!({ "method": "x" }))["error"]["code"],
        "invalidRequest"
    );
    let uncropped = preview(json!({ "crop": false }));
    assert_eq!(uncropped["result"]["width"].as_u64(), Some(160));
    assert_eq!(
        preview(json!({ "preset": "x" }))["error"]["code"],
        "invalidRequest"
    );
    // The same frames again: alignment and proxies carry over.
    let again = render(&files);
    // The same image; only the time stamp of the embedded color profile in
    // the JPEG header may differ.
    let image_data = |reply: &Value| {
        let url = reply["result"]["preview"].as_str().unwrap().to_owned();
        url[url.len() / 2..].to_owned()
    };
    assert_eq!(image_data(&again), image_data(&first));
    assert_eq!(preview(json!({}))["result"]["proxy"], true);
}

#[test]
fn errors_and_cancellation() {
    let jobs = Jobs::new();
    assert_eq!(
        outcome(&jobs, &json!({ "method": "nope" }))["error"]["code"],
        "methodNotFound"
    );
    let not_json = finish(&jobs, jobs.start("{"));
    assert_eq!(not_json.last().unwrap()["error"]["code"], "invalidRequest");
    let missing = outcome(
        &jobs,
        &json!({ "method": "stack.render", "params": { "paths": ["/nonexistent/a.tif"] } }),
    );
    assert_eq!(missing["error"]["code"], "failed");
    let unreadable = outcome(
        &jobs,
        &json!({ "method": "stack.import", "params": { "paths": ["/nonexistent/a.tif"] } }),
    );
    assert_eq!(unreadable["error"]["code"], "failed");
    let no_path = outcome(&jobs, &json!({ "method": "stack.export", "params": {} }));
    assert_eq!(no_path["error"]["code"], "invalidRequest");
    let bad_color = outcome(
        &jobs,
        &json!({ "method": "stack.export", "params": { "path": "a.tif", "colorSpace": "x" } }),
    );
    assert_eq!(bad_color["error"]["code"], "invalidRequest");
    let unrendered = outcome(
        &jobs,
        &json!({ "method": "stack.export", "params": { "path": "a.tif" } }),
    );
    assert_eq!(
        unrendered["error"]["message"],
        "nothing has been rendered yet"
    );
    for params in [
        json!({ "paths": [], "model": "x" }),
        json!({ "paths": [], "preset": "x" }),
    ] {
        let bad = outcome(
            &jobs,
            &json!({ "method": "stack.render", "params": params }),
        );
        assert_eq!(bad["error"]["code"], "invalidRequest");
    }

    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let id =
        jobs.start(&json!({ "method": "stack.render", "params": { "paths": files } }).to_string());
    assert!(jobs.cancel(id));
    let events = finish(&jobs, id);
    assert_eq!(events.last().unwrap()["error"]["code"], "cancelled");
    assert!(!jobs.cancel(id));
    // A forgotten job is done with no events.
    assert_eq!(jobs.poll(id), r#"{"done":true,"events":[]}"#);
}

#[test]
fn demo_stacks() {
    let jobs = Jobs::new();
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("demo");
    let done = outcome(
        &jobs,
        &json!({ "method": "demo.create", "params": { "directory": target, "frames": 3, "width": 96, "height": 64 } }),
    );
    let paths = done["result"]["paths"].as_array().unwrap();
    assert_eq!(paths.len(), 3);
    assert!(
        paths[0]
            .as_str()
            .unwrap()
            .ends_with("StackWerk Demo 01.tif")
    );
    assert_eq!(
        read(Path::new(paths[2].as_str().unwrap()))
            .unwrap()
            .image
            .width(),
        96
    );
    let small = outcome(
        &jobs,
        &json!({ "method": "demo.create", "params": { "directory": target, "frames": 1 } }),
    );
    assert_eq!(small["error"]["code"], "invalidRequest");
    let tiny = outcome(
        &jobs,
        &json!({ "method": "demo.create", "params": { "directory": target, "frames": 2, "width": 32 } }),
    );
    assert_eq!(tiny["error"]["code"], "invalidRequest");
    let missing = outcome(&jobs, &json!({ "method": "demo.create", "params": {} }));
    assert_eq!(missing["error"]["code"], "invalidRequest");
    let file = dir.path().join("file");
    std::fs::write(&file, "x").unwrap();
    let blocked = outcome(
        &jobs,
        &json!({ "method": "demo.create", "params": { "directory": file.join("sub"), "frames": 2, "width": 64, "height": 64 } }),
    );
    assert_eq!(blocked["error"]["code"], "failed");
}

#[test]
fn keeps_every_result_until_it_is_forgotten() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let jobs = Jobs::new();
    let render = |paths: &[String]| {
        outcome(
            &jobs,
            &json!({ "method": "stack.render", "params": { "paths": paths, "previewSize": 64 } }),
        )
    };
    let depth = |params: Value| {
        outcome(
            &jobs,
            &json!({ "method": "result.depth", "params": params }),
        )
    };
    let preview = |params: Value| {
        outcome(
            &jobs,
            &json!({ "method": "stack.preview", "params": params }),
        )
    };
    let first = render(&files);
    let again = render(&files);
    // Every render is kept under its own id.
    let (first_id, again_id) = (first["result"]["id"].clone(), again["result"]["id"].clone());
    assert_eq!(again["result"]["kept"], json!([first_id, again_id]));
    // Other frames start over, and the earlier results stay.
    let fewer = render(&files[..2]);
    assert_eq!(fewer["result"]["frames"].as_array().unwrap().len(), 2);
    let fewer_id = fewer["result"]["id"].clone();
    let tile = |id: &Value| {
        outcome(
            &jobs,
            &json!({ "method": "result.tile", "params": { "id": id, "width": 10, "height": 10 } }),
        )
    };
    assert_eq!(tile(&first_id)["result"]["width"].as_u64(), Some(10));
    assert_eq!(tile(&fewer_id)["result"]["width"].as_u64(), Some(10));
    // The depth map needs the result's own stack.
    assert_eq!(
        depth(json!({ "id": first_id }))["error"]["code"],
        "invalidRequest"
    );
    assert!(depth(json!({ "id": fewer_id }))["result"]["width"].is_u64());
    // A cancelled render keeps the earlier results; previews still work.
    let id = jobs.start(
        &json!({ "method": "stack.render", "params": { "paths": &files[..2] } }).to_string(),
    );
    assert!(jobs.cancel(id));
    finish(&jobs, id);
    assert_eq!(
        outcome(
            &jobs,
            &json!({ "method": "result.histogram", "params": { "id": fewer_id } })
        )["result"]["pixels"]
            .as_u64()
            .map(|p| p > 0),
        Some(true)
    );
    assert_eq!(preview(json!({}))["result"]["proxy"], true);
    // Forgotten results are gone.
    let forget = outcome(
        &jobs,
        &json!({ "method": "result.forget", "params": { "ids": [first_id, "x", 999] } }),
    );
    assert_eq!(forget["result"]["kept"], json!([again_id, fewer_id]));
    assert_eq!(tile(&first_id)["error"]["code"], "invalidRequest");
}

#[test]
fn tiles_of_aligned_source_frames() {
    let dir = tempfile::tempdir().unwrap();
    let files = stack_files(dir.path(), 3);
    let jobs = Jobs::new();
    let frame_tile =
        |params: Value| outcome(&jobs, &json!({ "method": "frame.tile", "params": params }));
    assert_eq!(
        frame_tile(json!({ "path": files[0], "frame": 0 }))["error"]["code"],
        "invalidRequest"
    );
    let render = outcome(
        &jobs,
        &json!({ "method": "stack.render", "params": { "paths": files, "previewSize": 64 } }),
    );
    let id = render["result"]["id"].clone();
    let width = render["result"]["width"].as_u64().unwrap();
    // A region of frame 1 in the result's geometry; the frame stays in
    // memory for the next tile.
    for _ in 0..2 {
        let tile = frame_tile(
            json!({ "id": id, "path": files[1], "frame": 1, "x": 5, "y": 6, "width": 30, "height": 20, "lossless": true }),
        );
        assert_eq!(
            (
                tile["result"]["x"].as_u64(),
                tile["result"]["width"].as_u64()
            ),
            (Some(5), Some(30))
        );
        assert!(
            tile["result"]["image"]
                .as_str()
                .unwrap()
                .starts_with("data:image/png")
        );
    }
    // The whole frame, cropped like the result.
    let whole =
        frame_tile(json!({ "path": files[2], "frame": 2, "width": 100_000, "height": 100_000 }));
    assert_eq!(whole["result"]["width"].as_u64(), Some(width));
    for (params, code) in [
        (json!({ "frame": 0 }), "invalidRequest"),
        (json!({ "path": files[0], "frame": 7 }), "invalidRequest"),
        (json!({ "path": files[0] }), "invalidRequest"),
        (
            json!({ "path": dir.path().join("missing.tif"), "frame": 0 }),
            "failed",
        ),
    ] {
        assert_eq!(frame_tile(params)["error"]["code"], code);
    }
    // A file of another size is not a frame of this result.
    let other = dir.path().join("other.tif");
    write(
        &other,
        &stackwerk_core::Image::from_planes(8, 8, vec![vec![0.5; 64]; 3]).unwrap(),
        OutputFormat::default(),
        &OutputMetadata::default(),
    )
    .unwrap();
    assert_eq!(
        frame_tile(json!({ "path": other, "frame": 0 }))["error"]["message"],
        "the frame does not match the result"
    );
}
