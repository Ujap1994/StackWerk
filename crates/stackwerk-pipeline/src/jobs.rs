//! Long-running jobs for the desktop app: every job runs on its own thread,
//! and the caller polls for its events (progress, result or error) and may
//! cancel it. Requests and events are JSON, so the Node.js addon only passes
//! strings through.
//!
//! Methods: `stack.import`, `stack.render`, `stack.preview`, `stack.export`,
//! `result.tile`, `result.depth`, `result.histogram`, `result.forget`,
//! `frame.tile` and `demo.create`. The results of the session are kept (see [`History`]):
//! jobs about a result name it by its `id` (the newest one without).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use stackwerk_align::{
    AlignOptions, Interpolation, MotionModel, OrderMode, Plane, ReferenceChoice, StackAlignment,
    warp_region,
};
use stackwerk_color::{ColorSpace, OutputProfile};
use stackwerk_core::{Image, Rect};
use stackwerk_fuse::{Method, Preset, Settings};
use stackwerk_io::{DecodeOptions, OutputFormat, SampleDepth, Subsampling, TiffCompression};

use crate::PipelineError;
use crate::cache::{FrameCache, load_cached};
use crate::demo::write_demo_stack;
use crate::export::{ExportRequest, export, export_depth, preview};
use crate::history::History;
use crate::import::import;
use crate::memory::DEFAULT_MEMORY_BUDGET;
use crate::observer::{Observer, Stage};
use crate::proxy::Proxies;
use crate::stack::{StackRequest, method_name, stack};
use crate::view::{ViewOptions, histogram, view};

/// Base64 (RFC 4648) of `bytes`.
#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A JPEG as a data URL for an `<img>` element.
fn jpeg_url(bytes: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", base64(bytes))
}

/// An error event's body.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Failure {
    code: &'static str,
    message: String,
}

impl Failure {
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            code: "invalidRequest",
            message: message.into(),
        }
    }
}

impl From<PipelineError> for Failure {
    fn from(error: PipelineError) -> Self {
        match error {
            PipelineError::Cancelled => Self {
                code: "cancelled",
                message: "cancelled".into(),
            },
            PipelineError::Invalid(message) => Self::invalid(message),
            other => Self {
                code: "failed",
                message: other.to_string(),
            },
        }
    }
}

/// The state of one job, shared with its thread.
#[derive(Default)]
struct Job {
    events: Mutex<Vec<Value>>,
    finished: AtomicBool,
    cancel: AtomicBool,
}

impl Job {
    fn push(&self, event: Value) {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event);
    }
}

impl Observer for Job {
    fn progress(&self, stage: Stage, done: usize, total: usize) {
        self.push(
            json!({ "type": "progress", "stage": stage.name(), "done": done, "total": total }),
        );
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// What the engine keeps of the last stack, and the session's results.
#[derive(Default)]
struct Rendered {
    /// The request of the last render that got as far as aligning.
    request: Option<StackRequest>,
    /// Its alignment.
    alignment: Option<StackAlignment>,
    /// Proxies of its aligned frames (shared with running previews).
    proxies: Option<Arc<Proxies>>,
    /// Counts stacks: a render of other frames starts a new one.
    stack: u32,
    /// The results; all stored on disk while a render runs.
    history: History,
}

/// What the engine keeps between jobs: the last stack and a disk cache of
/// its frames.
struct Current {
    rendered: Mutex<Rendered>,
    cache: Mutex<Arc<FrameCache>>,
    /// The last frame read for frame tiles.
    frame: Mutex<Option<(PathBuf, Arc<Image>)>>,
}

impl Current {
    /// The frame cache, in `folder` when one is given (a new cache when the
    /// folder changes).
    fn cache_in(&self, folder: Option<&str>) -> Arc<FrameCache> {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(folder) = folder.map(Path::new).filter(|f| *f != cache.parent()) {
            *cache = Arc::new(FrameCache::new(folder, 0));
        }
        Arc::clone(&cache)
    }

    /// Frame `path` in the working space, read through the frame cache; the
    /// last one stays in memory.
    fn frame(&self, path: &Path) -> Result<Arc<Image>, Failure> {
        let mut last = self.frame.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, image)) = last.as_ref().filter(|(p, _)| p == path) {
            return Ok(Arc::clone(image));
        }
        // The previous frame is freed before the next one is read.
        *last = None;
        let cache = self.cache_in(None);
        let (image, _) = load_cached(path, DecodeOptions::default(), Some(&cache))?;
        let image = Arc::new(image);
        *last = Some((path.to_path_buf(), Arc::clone(&image)));
        Ok(image)
    }
}

/// Whether two requests stack the same frames the same way (so alignment
/// and proxies carry over).
fn same_frames(a: &StackRequest, b: &StackRequest) -> bool {
    (&a.inputs, &a.alignment, a.interpolation, a.decode)
        == (&b.inputs, &b.alignment, b.interpolation, b.decode)
}

/// The running and finished jobs, and the last rendered result.
pub struct Jobs {
    running: Mutex<HashMap<u32, Arc<Job>>>,
    next: AtomicU32,
    current: Arc<Current>,
}

impl Default for Jobs {
    fn default() -> Self {
        Self {
            running: Mutex::default(),
            next: AtomicU32::default(),
            current: Arc::new(Current {
                rendered: Mutex::default(),
                cache: Mutex::new(Arc::new(FrameCache::new(&std::env::temp_dir(), 0))),
                frame: Mutex::default(),
            }),
        }
    }
}

impl Jobs {
    /// An empty job list.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a job for a JSON request `{"method": …, "params": {…}}` and
    /// returns its id. Problems with the request become its error event.
    pub fn start(&self, request: &str) -> u32 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let job = Arc::new(Job::default());
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, Arc::clone(&job));
        let current = Arc::clone(&self.current);
        let request = request.to_owned();
        std::thread::spawn(move || {
            let outcome = serde_json::from_str::<Value>(&request)
                .map_err(|e| Failure::invalid(format!("not JSON: {e}")))
                .and_then(|value| {
                    let method = value["method"].as_str().unwrap_or_default().to_owned();
                    run(&method, &value["params"], &job, &current)
                });
            job.push(match outcome {
                Ok(result) => json!({ "type": "result", "result": result }),
                Err(failure) => json!({ "type": "error", "error": { "code": failure.code, "message": failure.message } }),
            });
            job.finished.store(true, Ordering::Release);
        });
        id
    }

    /// The new events of a job as JSON `{"events": […], "done": bool}`; a
    /// finished job is forgotten once its last events were collected.
    #[must_use]
    pub fn poll(&self, id: u32) -> String {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(job) = running.get(&id).cloned() else {
            return json!({ "events": [], "done": true }).to_string();
        };
        // Read `finished` first: events pushed before it are then all there.
        let done = job.finished.load(Ordering::Acquire);
        let events =
            std::mem::take(&mut *job.events.lock().unwrap_or_else(PoisonError::into_inner));
        if done {
            running.remove(&id);
        }
        json!({ "events": events, "done": done }).to_string()
    }

    /// Asks a job to stop; false if there is no such job.
    pub fn cancel(&self, id: u32) -> bool {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
            .is_some_and(|job| {
                job.cancel.store(true, Ordering::Relaxed);
                true
            })
    }
}

/// Runs one method.
fn run(method: &str, params: &Value, job: &Job, current: &Current) -> Result<Value, Failure> {
    match method {
        "stack.import" => import_frames(params, job),
        "stack.render" => render(params, job, current),
        "stack.preview" => preview_settings(params, current),
        "stack.export" => export_result(params, current),
        "result.tile" => tile(params, current),
        "frame.tile" => frame_tile(params, current),
        "result.depth" => depth(params, current),
        "result.histogram" => result_histogram(params, current),
        "result.forget" => Ok(forget(params, current)),
        "demo.create" => demo(params),
        other => Err(Failure {
            code: "methodNotFound",
            message: format!("unknown method {other:?}"),
        }),
    }
}

fn paths(params: &Value) -> Result<Vec<PathBuf>, Failure> {
    let list = params["paths"]
        .as_array()
        .ok_or_else(|| Failure::invalid("paths must be a list"))?;
    list.iter()
        .map(|p| {
            p.as_str()
                .map(PathBuf::from)
                .ok_or_else(|| Failure::invalid("paths must be strings"))
        })
        .collect()
}

fn size(params: &Value, key: &str, default: usize) -> usize {
    params[key].as_u64().map_or(default, |v| {
        usize::try_from(v).unwrap_or(default).clamp(16, 8192)
    })
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The memory budget of a request in bytes.
fn memory_budget(params: &Value) -> u64 {
    params["memoryBudget"]
        .as_u64()
        .unwrap_or(DEFAULT_MEMORY_BUDGET)
}

fn import_frames(params: &Value, job: &Job) -> Result<Value, Failure> {
    let frames = import(
        &paths(params)?,
        size(params, "thumbnailSize", 256),
        memory_budget(params),
        job,
    )?;
    let list: Vec<Value> = frames
        .iter()
        .map(|f| {
            json!({
                "path": f.path.to_string_lossy(),
                "name": file_name(&f.path),
                "width": f.width,
                "height": f.height,
                "format": f.format,
                "focusDistance": f.focus_distance,
                "sharpness": f.sharpness,
                "thumbnail": jpeg_url(&f.thumbnail),
            })
        })
        .collect();
    Ok(json!({ "frames": list }))
}

/// The fusion settings of a render request: preset, then overrides.
fn settings(params: &Value) -> Result<Settings, Failure> {
    let mut settings = match params["preset"].as_str() {
        None => Settings::default(),
        Some("insects") => Preset::Insects.settings(),
        Some("minerals") => Preset::Minerals.settings(),
        Some("flowers") => Preset::Flowers.settings(),
        Some("product") => Preset::Product.settings(),
        Some(other) => return Err(Failure::invalid(format!("unknown preset {other:?}"))),
    };
    settings.method = match params["method"].as_str() {
        None => settings.method,
        Some("pyramid") => Method::Pyramid,
        Some("depthmap") => Method::DepthMap,
        Some("weighted") => Method::Weighted,
        Some(other) => return Err(Failure::invalid(format!("unknown method {other:?}"))),
    };
    if let Some(smoothing) = params["smoothing"].as_f64() {
        #[allow(clippy::cast_possible_truncation)] // clamped to 0..50
        let smoothing = smoothing.clamp(0.0, 50.0) as f32;
        settings.depth_map.smoothing = smoothing;
        settings.weighted.smoothing = smoothing;
        settings.pyramid.color.smoothing = smoothing;
    }
    if let Some(radius) = params["radius"].as_u64() {
        settings.depth_map.radius = usize::try_from(radius.min(100)).unwrap_or(100);
    }
    Ok(settings)
}

/// The alignment options of a render request.
fn alignment(params: &Value) -> Result<AlignOptions, Failure> {
    let model = match params["model"].as_str() {
        None | Some("similarity") => MotionModel::Similarity,
        Some("translation") => MotionModel::Translation,
        Some("affine") => MotionModel::Affine,
        Some("homography") => MotionModel::Homography,
        Some(other) => return Err(Failure::invalid(format!("unknown model {other:?}"))),
    };
    let order = match params["order"].as_str() {
        None | Some("auto") => OrderMode::Auto,
        Some("given") => OrderMode::AsGiven,
        Some(other) => return Err(Failure::invalid(format!("unknown order {other:?}"))),
    };
    let reference = match params["reference"].as_str() {
        None | Some("middle") => ReferenceChoice::Middle,
        Some("sharpest") => ReferenceChoice::Sharpest,
        Some("first") => ReferenceChoice::First,
        Some("last") => ReferenceChoice::Last,
        Some(other) => return Err(Failure::invalid(format!("unknown reference {other:?}"))),
    };
    let exposure = params["exposure"].as_bool().unwrap_or(true);
    let chromatic_aberration = params["chromaticAberration"].as_bool().unwrap_or(true);
    Ok(AlignOptions {
        model,
        order,
        reference,
        exposure,
        chromatic_aberration,
        ..AlignOptions::default()
    })
}

/// The JSON of a result's alignment report.
fn frame_report(alignment: &StackAlignment) -> Vec<Value> {
    alignment
        .frames
        .iter()
        .map(|f| {
            let flags: Vec<String> = f.flags.iter().map(|flag| format!("{flag:?}")).collect();
            json!({ "index": f.index, "correlation": f.correlation, "flags": flags })
        })
        .collect()
}

fn render(params: &Value, job: &Job, current: &Current) -> Result<Value, Failure> {
    let mut request = StackRequest {
        inputs: paths(params)?,
        alignment: alignment(params)?,
        interpolation: Interpolation::Bicubic,
        fusion: settings(params)?,
        depth_map: params["depthMap"].as_bool().unwrap_or(false),
        crop: params["crop"].as_bool().unwrap_or(true),
        decode: DecodeOptions::default(),
        memory_budget: memory_budget(params),
        proxies: true,
        known_alignment: None,
        cache: None,
    };
    let cache = current.cache_in(params["scratchFolder"].as_str());
    request.cache = Some(Arc::clone(&cache));
    {
        // Earlier results go to disk, freeing their memory for the stack.
        // The same frames keep their alignment and proxies.
        let mut rendered = current
            .rendered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        rendered.history.unload(&cache);
        if rendered
            .request
            .as_ref()
            .is_some_and(|last| same_frames(last, &request))
        {
            request.known_alignment.clone_from(&rendered.alignment);
            request.proxies = false;
        } else {
            rendered.request = None;
            rendered.alignment = None;
            rendered.proxies = None;
            rendered.stack += 1;
            cache.clear();
        }
        cache.set_limit(FrameCache::limit_for(&request.inputs));
    }
    let mut result = stack(&request, job)?;
    let mut value = json!({
        "width": result.image.width(),
        "height": result.image.height(),
        "method": method_name(result.method),
        "preview": jpeg_url(&preview(&result.image, size(params, "previewSize", 2048))?),
        "frames": frame_report(&result.alignment),
    });
    let mut rendered = current
        .rendered
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(proxies) = result.proxies.take() {
        rendered.proxies = Some(Arc::new(proxies));
    }
    rendered.alignment = Some(result.alignment.clone());
    let stack = rendered.stack;
    value["id"] = json!(rendered.history.add(result, stack, &cache));
    value["kept"] = json!(rendered.history.ids());
    request.known_alignment = None;
    rendered.request = Some(request);
    Ok(value)
}

/// The result a request names by `id` (the newest one without).
fn result_id(params: &Value) -> Option<u32> {
    params["id"].as_u64().and_then(|id| u32::try_from(id).ok())
}

/// Removes the results whose ids are in `ids`; returns the ids kept.
fn forget(params: &Value, current: &Current) -> Value {
    let mut rendered = current
        .rendered
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    for id in params["ids"].as_array().into_iter().flatten() {
        if let Some(id) = id.as_u64().and_then(|id| u32::try_from(id).ok()) {
            rendered.history.remove(id);
        }
    }
    json!({ "kept": rendered.history.ids() })
}

/// A preview of other fusion settings from the proxies of the last stack.
fn preview_settings(params: &Value, current: &Current) -> Result<Value, Failure> {
    let settings = settings(params)?;
    let proxies = current
        .rendered
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .proxies
        .clone()
        .ok_or_else(no_result)?;
    let (image, _) = proxies.fuse(&settings, false, params["crop"].as_bool().unwrap_or(true));
    let factor = proxies.factor();
    Ok(json!({
        "width": image.width() * factor,
        "height": image.height() * factor,
        "method": method_name(settings.method),
        "preview": jpeg_url(&preview(&image, size(params, "previewSize", 2048))?),
        "proxy": true,
    }))
}

/// The depth map of the last stack with the given fusion settings (for
/// result `id`, if it was made from that stack), from its proxies: where each frame is in best focus, as little-endian 16-bit
/// values (0 = first frame, 65535 = last frame) of at most `maxSize`
/// pixels on the longer side, cropped like the result.
fn depth(params: &Value, current: &Current) -> Result<Value, Failure> {
    let settings = settings(params)?;
    let proxies = {
        let rendered = current
            .rendered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // A result of other frames cannot use this stack's proxies.
        let other = result_id(params)
            .is_some_and(|id| rendered.history.stack_of(id) != Some(rendered.stack));
        rendered
            .proxies
            .clone()
            .filter(|_| !other)
            .ok_or_else(no_result)?
    };
    let depth = proxies.depth(&settings, params["crop"].as_bool().unwrap_or(true));
    let plane = Plane::channel(&depth, 0);
    let plane = plane.shrink(Plane::factor_for(
        plane.width,
        plane.height,
        size(params, "maxSize", 1024),
    ));
    let bytes: Vec<u8> = plane
        .data
        .iter()
        .flat_map(|&d| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // in 0..=65535
            let value = (d.clamp(0.0, 1.0) * 65535.0).round() as u16;
            value.to_le_bytes()
        })
        .collect();
    Ok(json!({
        "width": plane.width,
        "height": plane.height,
        "frames": proxies.count(),
        "data": base64(&bytes),
    }))
}

/// The output format for a file name and options.
fn output_format(path: &Path, params: &Value) -> Result<OutputFormat, Failure> {
    let depth = match params["depth"].as_u64() {
        Some(8) => SampleDepth::Uint8,
        None | Some(16) => SampleDepth::Uint16,
        Some(32) => SampleDepth::Float32,
        Some(other) => return Err(Failure::invalid(format!("unsupported depth {other}"))),
    };
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "tif" | "tiff" => Ok(OutputFormat::Tiff {
            depth,
            compression: TiffCompression::Deflate,
        }),
        "png" => Ok(OutputFormat::Png { depth }),
        "jpg" | "jpeg" => Ok(OutputFormat::Jpeg {
            quality: params["quality"]
                .as_u64()
                .map_or(95, |q| u8::try_from(q.clamp(1, 100)).unwrap_or(95)),
            subsampling: Subsampling::Full,
        }),
        "dng" => Ok(OutputFormat::Dng { depth }),
        _ => Err(Failure::invalid(format!(
            "cannot tell the format of {}",
            path.display()
        ))),
    }
}

fn color_space(params: &Value) -> Result<ColorSpace, Failure> {
    match params["colorSpace"].as_str() {
        None | Some("srgb") => Ok(ColorSpace::Srgb),
        Some("display-p3") => Ok(ColorSpace::DisplayP3),
        Some("adobe-rgb-compatible") => Ok(ColorSpace::AdobeRgbCompatible),
        Some("prophoto") => Ok(ColorSpace::ProPhoto),
        Some("linear-rec2020") => Ok(ColorSpace::LinearRec2020),
        Some(other) => Err(Failure::invalid(format!("unknown color space {other:?}"))),
    }
}

fn no_result() -> Failure {
    Failure::invalid("nothing has been rendered yet")
}

fn export_result(params: &Value, current: &Current) -> Result<Value, Failure> {
    let path = PathBuf::from(
        params["path"]
            .as_str()
            .ok_or_else(|| Failure::invalid("path must be a string"))?,
    );
    let request = ExportRequest {
        format: output_format(&path, params)?,
        profile: OutputProfile::Space(color_space(params)?),
        strip_personal: params["stripPersonal"].as_bool().unwrap_or(false),
        path,
    };
    let cache = current.cache_in(None);
    let mut rendered = current
        .rendered
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let (result, _) = rendered
        .history
        .get(result_id(params), &cache)
        .ok_or_else(no_result)?;
    export(result, &request)?;
    let depth_path = params["depthMapPath"].as_str().map(PathBuf::from);
    if let (Some(path), Some(depth)) = (&depth_path, &result.depth) {
        export_depth(depth, path)?;
    }
    Ok(
        json!({ "path": request.path.to_string_lossy(), "depthMap": depth_path.filter(|_| result.depth.is_some()).map(|p| p.to_string_lossy().into_owned()) }),
    )
}

fn demo(params: &Value) -> Result<Value, Failure> {
    let directory = params["directory"]
        .as_str()
        .ok_or_else(|| Failure::invalid("directory must be a string"))?;
    let count = |key: &str, default: u64| {
        usize::try_from(params[key].as_u64().unwrap_or(default).min(4096)).unwrap_or(0)
    };
    let paths = write_demo_stack(
        Path::new(directory),
        count("frames", 8),
        count("width", 960),
        count("height", 640),
    )?;
    let list: Vec<String> = paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    Ok(json!({ "paths": list }))
}

/// The region a tile request asks for in an image of `w × h` pixels: at
/// least one pixel, inside the image.
fn requested_region(params: &Value, (w, h): (usize, usize)) -> Rect {
    let coordinate = |key: &str, limit: usize| {
        params[key]
            .as_u64()
            .map_or(0, |v| usize::try_from(v).unwrap_or(limit).min(limit))
    };
    let (x, y) = (coordinate("x", w - 1), coordinate("y", h - 1));
    Rect {
        x: x.cast_signed(),
        y: y.cast_signed(),
        width: coordinate("width", w - x).max(1),
        height: coordinate("height", h - y).max(1),
    }
}

/// A tile reply: where the region is and its view as a data URL.
fn tile_reply(rect: Rect, region: &Image, params: &Value) -> Result<Value, Failure> {
    let options = ViewOptions {
        max_size: size(params, "maxSize", 1024),
        lossless: params["lossless"].as_bool().unwrap_or(false),
        clipping: params["clipping"].as_bool().unwrap_or(false),
    };
    let mime = if options.lossless { "png" } else { "jpeg" };
    let image = format!(
        "data:image/{mime};base64,{}",
        base64(&view(region, options)?)
    );
    Ok(
        json!({ "x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height, "image": image }),
    )
}

fn tile(params: &Value, current: &Current) -> Result<Value, Failure> {
    let cache = current.cache_in(None);
    let mut rendered = current
        .rendered
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let (result, _) = rendered
        .history
        .get(result_id(params), &cache)
        .ok_or_else(no_result)?;
    let rect = requested_region(params, (result.image.width(), result.image.height()));
    tile_reply(rect, &result.image.region(rect), params)
}

/// A tile of frame `frame` (its position among the files the result was
/// made from, at `path`) aligned and cropped like result `id`: for
/// comparing the result with a source frame. The last frame read stays in
/// memory for the next tiles.
fn frame_tile(params: &Value, current: &Current) -> Result<Value, Failure> {
    let path = PathBuf::from(
        params["path"]
            .as_str()
            .ok_or_else(|| Failure::invalid("path must be a string"))?,
    );
    let index = params["frame"].as_u64().unwrap_or(u64::MAX);
    let (alignment, crop, size) = {
        let rendered = current
            .rendered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let stack = rendered
            .history
            .alignment(result_id(params))
            .ok_or_else(no_result)?;
        let frame = stack
            .frames
            .iter()
            .find(|f| f.index as u64 == index)
            .ok_or_else(|| Failure::invalid(format!("the result has no frame {index}")))?;
        let crop = stack.crop.unwrap_or(Rect {
            x: 0,
            y: 0,
            width: stack.width,
            height: stack.height,
        });
        (frame.clone(), crop, (stack.width, stack.height))
    };
    let image = current.frame(&path)?;
    if (image.width(), image.height()) != size {
        return Err(Failure::invalid("the frame does not match the result"));
    }
    let rect = requested_region(params, (crop.width, crop.height));
    let inside = Rect {
        x: rect.x + crop.x,
        y: rect.y + crop.y,
        ..rect
    };
    let region = warp_region(&image, &alignment, Interpolation::Bicubic, inside);
    tile_reply(rect, &region, params)
}

/// The histogram of the last result in sRGB (256 bins each of red, green,
/// blue and luminance) and how many pixels are clipped.
fn result_histogram(params: &Value, current: &Current) -> Result<Value, Failure> {
    let cache = current.cache_in(None);
    let mut rendered = current
        .rendered
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let (result, _) = rendered
        .history
        .get(result_id(params), &cache)
        .ok_or_else(no_result)?;
    let counts = histogram(&result.image)?;
    let [red, green, blue, luminance] = &counts.bins;
    Ok(json!({
        "red": red,
        "green": green,
        "blue": blue,
        "luminance": luminance,
        "highlights": counts.clipped.0,
        "shadows": counts.clipped.1,
        "pixels": counts.pixels,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc_4648() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (input, expected) in cases {
            assert_eq!(base64(input.as_bytes()), expected);
        }
        assert!(jpeg_url(&[0xFF]).starts_with("data:image/jpeg;base64,"));
    }

    #[test]
    fn failures_from_pipeline_errors() {
        assert_eq!(Failure::from(PipelineError::Cancelled).code, "cancelled");
        assert_eq!(
            Failure::from(PipelineError::Invalid("x".into())).code,
            "invalidRequest"
        );
        let missing = stackwerk_io::read(Path::new("/nonexistent/file.tif")).unwrap_err();
        assert_eq!(Failure::from(PipelineError::Io(missing)).code, "failed");
    }

    #[test]
    fn request_options() {
        let defaults = settings(&json!({})).unwrap();
        assert_eq!(defaults.method, Method::Pyramid);
        assert_eq!(
            settings(&json!({ "preset": "minerals" })).unwrap().method,
            Method::DepthMap
        );
        assert_eq!(
            settings(&json!({ "preset": "insects" })).unwrap().method,
            Method::Pyramid
        );
        assert_eq!(
            settings(&json!({ "preset": "flowers" })).unwrap().method,
            Method::Weighted
        );
        assert_eq!(
            settings(&json!({ "preset": "product" }))
                .unwrap()
                .depth_map
                .radius,
            4
        );
        let custom =
            settings(&json!({ "method": "weighted", "smoothing": 4.0, "radius": 7 })).unwrap();
        assert_eq!(
            (
                custom.method,
                custom.weighted.smoothing,
                custom.depth_map.radius
            ),
            (Method::Weighted, 4.0, 7)
        );
        assert_eq!(
            settings(&json!({ "method": "depthmap" })).unwrap().method,
            Method::DepthMap
        );
        assert_eq!(
            settings(&json!({ "method": "pyramid" })).unwrap().method,
            Method::Pyramid
        );
        assert!(settings(&json!({ "preset": "x" })).is_err());
        assert!(settings(&json!({ "method": "x" })).is_err());
        let options = alignment(&json!({ "model": "affine", "order": "given", "reference": "first", "exposure": false, "chromaticAberration": false })).unwrap();
        assert_eq!(
            (options.model, options.order, options.reference),
            (
                MotionModel::Affine,
                OrderMode::AsGiven,
                ReferenceChoice::First
            )
        );
        assert!(!options.exposure);
        assert!(!options.chromatic_aberration);
        for (model, expected) in [
            ("translation", MotionModel::Translation),
            ("homography", MotionModel::Homography),
            ("similarity", MotionModel::Similarity),
        ] {
            assert_eq!(
                alignment(&json!({ "model": model })).unwrap().model,
                expected
            );
        }
        for (reference, expected) in [
            ("sharpest", ReferenceChoice::Sharpest),
            ("last", ReferenceChoice::Last),
            ("middle", ReferenceChoice::Middle),
        ] {
            assert_eq!(
                alignment(&json!({ "reference": reference }))
                    .unwrap()
                    .reference,
                expected
            );
        }
        assert_eq!(
            alignment(&json!({ "order": "auto" })).unwrap().order,
            OrderMode::Auto
        );
        for bad in [
            json!({ "model": "x" }),
            json!({ "order": "x" }),
            json!({ "reference": "x" }),
        ] {
            assert!(alignment(&bad).is_err());
        }
        assert_eq!(size(&json!({ "s": 3 }), "s", 9), 16);
        assert_eq!(size(&json!({}), "s", 9), 9);
        assert!(paths(&json!({ "paths": [1] })).is_err());
        assert!(paths(&json!({})).is_err());
        assert_eq!(file_name(Path::new("/")), "/");
    }

    #[test]
    fn output_formats_and_color_spaces() {
        let p = |name: &str| PathBuf::from(name);
        assert!(matches!(
            output_format(&p("a.tif"), &json!({ "depth": 32 })),
            Ok(OutputFormat::Tiff {
                depth: SampleDepth::Float32,
                ..
            })
        ));
        assert!(matches!(
            output_format(&p("a.png"), &json!({ "depth": 8 })),
            Ok(OutputFormat::Png {
                depth: SampleDepth::Uint8
            })
        ));
        assert!(matches!(
            output_format(&p("a.JPG"), &json!({ "quality": 500 })),
            Ok(OutputFormat::Jpeg { quality: 100, .. })
        ));
        assert!(matches!(
            output_format(&p("a.jpeg"), &json!({})),
            Ok(OutputFormat::Jpeg { quality: 95, .. })
        ));
        assert!(matches!(
            output_format(&p("a.dng"), &json!({})),
            Ok(OutputFormat::Dng {
                depth: SampleDepth::Uint16
            })
        ));
        assert!(output_format(&p("a.bmp"), &json!({})).is_err());
        assert!(output_format(&p("a.tif"), &json!({ "depth": 12 })).is_err());
        for (name, space) in [
            ("srgb", ColorSpace::Srgb),
            ("display-p3", ColorSpace::DisplayP3),
            ("adobe-rgb-compatible", ColorSpace::AdobeRgbCompatible),
            ("prophoto", ColorSpace::ProPhoto),
            ("linear-rec2020", ColorSpace::LinearRec2020),
        ] {
            assert_eq!(color_space(&json!({ "colorSpace": name })).unwrap(), space);
        }
        assert_eq!(color_space(&json!({})).unwrap(), ColorSpace::Srgb);
        assert!(color_space(&json!({ "colorSpace": "x" })).is_err());
    }
}
