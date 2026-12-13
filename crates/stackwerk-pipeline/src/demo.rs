//! The synthetic demo stack: frames of a procedural scene (hairs in front
//! of a textured background) rendered by the quality lab with realistic
//! defocus, breathing, shift, flicker and noise. For trying StackWerk, for
//! the documentation's screenshots and for end-to-end tests; it contains no
//! photograph.

use std::path::{Path, PathBuf};

use stackwerk_io::{IoError, OutputFormat, OutputMetadata, SampleDepth, TiffCompression, write};
use stackwerk_lab::{SceneKind, StackConfig, generate, render};

use crate::{PipelineError, Result};

/// Writes `frames` frames of `width × height` pixels as 16-bit TIFF files
/// named `StackWerk Demo 01.tif`, … into `directory` (created if needed).
///
/// # Errors
///
/// For fewer than two frames, sizes below 64 pixels, or if writing fails.
pub fn write_demo_stack(
    directory: &Path,
    frames: usize,
    width: usize,
    height: usize,
) -> Result<Vec<PathBuf>> {
    if frames < 2 || width.min(height) < 64 {
        return Err(PipelineError::Invalid(
            "a demo stack needs at least 2 frames of 64 × 64 pixels".into(),
        ));
    }
    std::fs::create_dir_all(directory).map_err(|source| IoError::Write {
        path: directory.to_path_buf(),
        source,
    })?;
    let truth = render(SceneKind::Hairs, width, height, 2026);
    let stack = generate(
        &truth,
        &StackConfig {
            frames,
            seed: 2026,
            ..StackConfig::default()
        },
    );
    let format = OutputFormat::Tiff {
        depth: SampleDepth::Uint16,
        compression: TiffCompression::Deflate,
    };
    stack
        .frames
        .iter()
        .enumerate()
        .map(|(i, frame)| {
            let path = directory.join(format!("StackWerk Demo {:02}.tif", i + 1));
            write(&path, frame, format, &OutputMetadata::default())?;
            Ok(path)
        })
        .collect()
}
