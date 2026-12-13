//! Importing frames: folders become the supported image files in them, and
//! every frame gets its size, focus distance and a small thumbnail.

use std::path::{Path, PathBuf};

use stackwerk_io::{DecodeOptions, Format, RawOptions, subject_distance};

use crate::Result;
use crate::export::preview;
use crate::load::load;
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
    /// A JPEG thumbnail whose longer side is at most the requested size.
    pub thumbnail: Vec<u8>,
}

/// Reads every file (RAW files at half size, which is fast) and makes a
/// thumbnail of at most `thumbnail_size` pixels.
///
/// # Errors
///
/// If a file cannot be read, or the observer cancels.
pub fn import(
    paths: &[PathBuf],
    thumbnail_size: usize,
    observer: &dyn Observer,
) -> Result<Vec<FrameInfo>> {
    let files = expand(paths);
    let options = DecodeOptions {
        raw: RawOptions {
            half_size: true,
            ..RawOptions::default()
        },
    };
    let mut frames = Vec::with_capacity(files.len());
    for (i, path) in files.iter().enumerate() {
        check(observer)?;
        let (image, info) = load(path, options)?;
        frames.push(FrameInfo {
            path: path.clone(),
            width: image.width(),
            height: image.height(),
            format: info.format.name(),
            focus_distance: info.exif.as_deref().and_then(subject_distance),
            thumbnail: preview(&image, thumbnail_size)?,
        });
        observer.progress(Stage::Import, i + 1, files.len());
    }
    Ok(frames)
}
