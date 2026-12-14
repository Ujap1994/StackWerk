//! Importing frames: folders become the supported image files in them, and
//! every frame gets its size, focus distance, sharpness and a small
//! thumbnail.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rayon::prelude::*;
use stackwerk_align::summarize;
use stackwerk_io::{DecodeOptions, Format, RawOptions, subject_distance};

use crate::Result;
use crate::export::preview;
use crate::load::load;
use crate::memory;
use crate::observer::{Observer, Stage, check};

/// Extensions of the non-RAW formats StackWerk reads.
const EXTENSIONS: &[&str] = &["tif", "tiff", "jpg", "jpeg", "png", "webp"];

/// Whether StackWerk reads files with this extension.
#[must_use]
pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|extension| {
            let lower = extension.to_ascii_lowercase();
            EXTENSIONS.contains(&lower.as_str()) || Format::is_raw_extension(&lower)
        })
}

/// Files in the given order; each folder becomes its supported files sorted
/// by name. Unsupported files and unreadable folders are skipped.
#[must_use]
pub fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut entries: Vec<PathBuf> = std::fs::read_dir(path).map_or_default(|dir| {
                dir.filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.is_file() && is_supported(p))
                    .collect()
            });
            entries.sort();
            files.extend(entries);
        } else if is_supported(path) {
            files.push(path.clone());
        }
    }
    files
}

/// What the app shows about a frame before stacking.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameInfo {
    /// The file.
    pub path: PathBuf,
    /// Width in pixels (as decoded for the thumbnail; RAW files at half size).
    pub width: usize,
    /// Height in pixels (as for `width`).
    pub height: usize,
    /// Format name, for example `RAW`.
    pub format: &'static str,
    /// Recorded focus distance in meters, if any.
    pub focus_distance: Option<f64>,
    /// How much detail is in focus: the mean of the frame's sharpness
    /// profile, comparable between the frames of a stack (not exposure
    /// dependent).
    pub sharpness: f64,
    /// A JPEG thumbnail whose longer side is at most the requested size.
    pub thumbnail: Vec<u8>,
}

/// Reads one file (RAW files at half size) and describes it.
fn frame_info(
    path: &Path,
    options: DecodeOptions,
    thumbnail_size: usize,
) -> Result<(FrameInfo, u64)> {
    let (image, info) = load(path, options)?;
    let focus_distance = info.exif.as_deref().and_then(subject_distance);
    let frame = FrameInfo {
        path: path.to_path_buf(),
        width: image.width(),
        height: image.height(),
        format: info.format.name(),
        focus_distance,
        sharpness: summarize(&image, focus_distance).total,
        thumbnail: preview(&image, thumbnail_size)?,
    };
    Ok((frame, image.pixel_count() as u64))
}

/// Reads every file (RAW files at half size, which is fast), measures its
/// sharpness and makes a thumbnail of at most `thumbnail_size` pixels.
/// After the first file, several files are read at a time as `budget`
/// (bytes) allows.
///
/// # Errors
///
/// If a file cannot be read, or the observer cancels.
///
/// # Panics
///
/// If the system cannot start threads.
pub fn import(
    paths: &[PathBuf],
    thumbnail_size: usize,
    budget: u64,
    observer: &dyn Observer,
) -> Result<Vec<FrameInfo>> {
    let files = expand(paths);
    let Some((first, rest)) = files.split_first() else {
        return Ok(Vec::new());
    };
    let options = DecodeOptions {
        raw: RawOptions {
            half_size: true,
            ..RawOptions::default()
        },
    };
    let count = files.len();
    check(observer)?;
    let (frame, pixels) = frame_info(first, options, thumbnail_size)?;
    observer.progress(Stage::Import, 1, count);
    let done = Mutex::new(1);
    let threads = memory::preview_decoders(budget, pixels, rayon::current_num_threads());
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .expect("threads for the import");
    let others: Vec<FrameInfo> = pool.install(|| {
        rest.par_iter()
            .map(|path| {
                check(observer)?;
                let (frame, _) = frame_info(path, options, thumbnail_size)?;
                let mut done = done.lock().expect("progress lock");
                *done += 1;
                observer.progress(Stage::Import, *done, count);
                Ok(frame)
            })
            .collect::<Result<_>>()
    })?;
    Ok(std::iter::once(frame).chain(others).collect())
}
