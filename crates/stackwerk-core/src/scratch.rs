//! Scratch space on disk: decoded and aligned frames of large stacks are
//! spilled to memory-mapped files instead of being kept in RAM. A scratch
//! folder removes itself when it is dropped.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use memmap2::Mmap;

use crate::image::Image;

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// A private scratch folder, deleted on drop.
#[derive(Debug)]
pub struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    /// Creates a new scratch folder inside `parent`.
    ///
    /// # Errors
    ///
    /// Any error from creating the folder.
    pub fn new_in(parent: &Path) -> io::Result<Self> {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!("stackwerk-{}-{id}", std::process::id()));
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    /// The folder.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes `image` to a file in this folder and maps it into memory.
    ///
    /// # Errors
    ///
    /// Any error from writing or mapping the file.
    pub fn spill(&self, image: &Image) -> io::Result<SpilledImage> {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let file = self.path.join(format!("image-{id}.f32"));
        let mut writer = BufWriter::new(File::create(&file)?);
        for plane in image.planes() {
            writer.write_all(bytemuck::cast_slice(plane))?;
        }
        writer
            .into_inner()
            .map_err(io::IntoInnerError::into_error)?;
        let map = map_file(&File::open(&file)?)?;
        Ok(SpilledImage {
            width: image.width(),
            height: image.height(),
            channels: image.channels(),
            map,
        })
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        // Best effort: a file still open on Windows is left for the OS.
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[allow(unsafe_code)]
fn map_file(file: &File) -> io::Result<Mmap> {
    // SAFETY: the file lives in the engine's private scratch folder and is
    // never written again after it has been mapped.
    unsafe { Mmap::map(file) }
}

/// An image stored in a memory-mapped scratch file.
#[derive(Debug)]
pub struct SpilledImage {
    width: usize,
    height: usize,
    channels: usize,
    map: Mmap,
}

impl SpilledImage {
    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// Number of channels.
    #[must_use]
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// One plane, read straight from the mapped file.
    ///
    /// # Panics
    ///
    /// If `channel` does not exist.
    #[must_use]
    pub fn plane(&self, channel: usize) -> &[f32] {
        assert!(channel < self.channels, "channel does not exist");
        let values: &[f32] = bytemuck::cast_slice(&self.map);
        let len = self.width * self.height;
        &values[channel * len..(channel + 1) * len]
    }

    /// Loads the image back into memory.
    ///
    /// # Panics
    ///
    /// Never for images written by [`ScratchDir::spill`].
    #[must_use]
    pub fn load(&self) -> Image {
        let planes = (0..self.channels).map(|c| self.plane(c).to_vec()).collect();
        Image::from_planes(self.width, self.height, planes).expect("spilled images are valid")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spills_and_loads_images() {
        let parent = tempfile::tempdir().unwrap();
        let scratch = ScratchDir::new_in(parent.path()).unwrap();
        let image =
            Image::from_planes(2, 2, vec![vec![1.0, 2.0, 3.0, 4.0], vec![-1.0; 4]]).unwrap();
        let spilled = scratch.spill(&image).unwrap();
        assert_eq!(
            (spilled.width(), spilled.height(), spilled.channels()),
            (2, 2, 2)
        );
        assert_eq!(spilled.plane(0), &[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(spilled.load(), image);
        let path = scratch.path().to_path_buf();
        assert!(path.starts_with(parent.path()));
        drop(spilled);
        drop(scratch);
        assert!(!path.exists());
    }

    #[test]
    #[should_panic(expected = "channel does not exist")]
    fn missing_channel_panics() {
        let parent = tempfile::tempdir().unwrap();
        let scratch = ScratchDir::new_in(parent.path()).unwrap();
        let spilled = scratch.spill(&Image::new(1, 1, 1).unwrap()).unwrap();
        let _ = spilled.plane(1);
    }

    #[test]
    fn reports_io_errors() {
        let parent = tempfile::tempdir().unwrap();
        let file = parent.path().join("not-a-folder");
        fs::write(&file, b"x").unwrap();
        assert!(ScratchDir::new_in(&file).is_err());

        let scratch = ScratchDir::new_in(parent.path()).unwrap();
        fs::remove_dir_all(scratch.path()).unwrap();
        assert!(scratch.spill(&Image::new(1, 1, 1).unwrap()).is_err());
    }
}
