//! `stackwerk benchmark`: timings on the user's own files.

// Byte and file counts are far below 2^52: converting them to f64 is exact.
#![allow(clippy::cast_precision_loss)]

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use clap::Subcommand;
use serde_json::json;
use stackwerk_io::{Format, read_with};

use crate::{CliError, RawArgs, memory};

#[derive(Debug, Subcommand)]
pub(crate) enum BenchmarkCommand {
    /// Decode every image in folders or files and report time and memory.
    Decode {
        /// Folders (all images inside) or image files.
        paths: Vec<PathBuf>,
        /// Print machine-readable JSON instead of text.
        #[arg(long)]
        json: bool,
        #[command(flatten)]
        raw: RawArgs,
    },
}

const IMAGE_EXTENSIONS: &[&str] = &["tif", "tiff", "jpg", "jpeg", "png", "webp"];

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|extension| {
            let lower = extension.to_ascii_lowercase();
            IMAGE_EXTENSIONS.contains(&lower.as_str()) || Format::is_raw_extension(&lower)
        })
}

/// The image files of `paths`: folders are listed (sorted), files kept.
fn collect(paths: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            let mut inside: Vec<PathBuf> = std::fs::read_dir(path)?
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|p| is_image(p))
                .collect();
            inside.sort();
            files.extend(inside);
        } else {
            files.push(path.clone());
        }
    }
    if files.is_empty() {
        return Err(CliError::Usage("no images to decode".into()));
    }
    Ok(files)
}

fn megabytes(bytes: usize) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

pub(crate) fn run(command: &BenchmarkCommand, out: &mut dyn Write) -> Result<(), CliError> {
    let BenchmarkCommand::Decode {
        paths,
        json: as_json,
        raw,
    } = command;
    let files = collect(paths)?;
    let options = raw.decode_options();
    let mut rows = Vec::with_capacity(files.len());
    let start = Instant::now();
    let base = memory::reset_peak();
    let mut peak = 0;
    for file in &files {
        memory::reset_peak();
        let started = Instant::now();
        let decoded = read_with(file, options)?;
        let seconds = started.elapsed().as_secs_f64();
        let used = memory::peak().saturating_sub(base);
        peak = peak.max(used);
        rows.push(json!({
            "file": file.file_name().map(|n| n.to_string_lossy().into_owned()),
            "width": decoded.image.width(),
            "height": decoded.image.height(),
            "seconds": seconds,
            "peakMegabytes": megabytes(used),
        }));
    }
    let total = start.elapsed().as_secs_f64();
    let summary = json!({
        "files": files.len(),
        "totalSeconds": total,
        "meanSeconds": total / files.len() as f64,
        "peakMegabytes": megabytes(peak),
        "threads": stackwerk_core::EngineInfo::current().threads,
        "results": rows,
    });
    let text = if *as_json {
        format!("{summary:#}\n")
    } else {
        let mut text = String::new();
        for row in &rows {
            let _ = writeln!(
                text,
                "{:<28} {:>5} × {:<5} {:>7.3} s {:>8.1} MB",
                row["file"].as_str().unwrap_or_default(),
                row["width"],
                row["height"],
                row["seconds"].as_f64().unwrap_or_default(),
                row["peakMegabytes"].as_f64().unwrap_or_default(),
            );
        }
        let _ = writeln!(
            text,
            "{} files in {:.2} s ({:.3} s per file), peak memory {:.1} MB",
            files.len(),
            total,
            total / files.len() as f64,
            megabytes(peak)
        );
        text
    };
    out.write_all(text.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_images() {
        for name in ["a.TIF", "b.png", "c.ARW", "d.dng", "e.webp", "f.jpeg"] {
            assert!(is_image(Path::new(name)), "{name}");
        }
        assert!(!is_image(Path::new("notes.txt")));
        assert!(!is_image(Path::new("noextension")));
    }

    #[test]
    fn collects_folders_and_files() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["b.png", "a.png", "readme.txt"] {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        let files = collect(&[dir.path().to_path_buf(), PathBuf::from("extra.tif")]).unwrap();
        let names: Vec<String> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["a.png", "b.png", "extra.tif"]);
        let empty = tempfile::tempdir().unwrap();
        assert!(matches!(
            collect(&[empty.path().to_path_buf()]),
            Err(CliError::Usage(_))
        ));
    }
}
