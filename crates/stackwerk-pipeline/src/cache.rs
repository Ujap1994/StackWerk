//! A disk cache of decoded frames: frames that are read again (the Depth Map
//! method's second pass, a new render of the same frames) are not decoded
//! again. Frames are stored without loss: as 16-bit integers when every value
//! is one of them (RAW files decode to such values), otherwise as 32-bit
//! floats. The cache keeps to a size limit and removes its directory when it
//! is dropped; directories left behind by a crashed process are removed when
//! the next one starts. Results of the session are stored in the same
//! directory and format, outside of the frame limit, and stay when the
//! frames are cleared.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::UNIX_EPOCH;

use rayon::prelude::*;
use stackwerk_core::Image;
use stackwerk_io::{DecodeOptions, Format, RawMetadata, SourceColor, SourceInfo};

use crate::Result;
use crate::load::load;

/// Directories of frame caches start with this name.
const PREFIX: &str = "stackwerk-frames-";

/// The first bytes of a cache file (and its version).
const MAGIC: &[u8; 5] = b"SWFC1";

/// Decoded frames on disk.
#[derive(Debug)]
pub struct FrameCache {
    parent: PathBuf,
    dir: PathBuf,
    /// The size limit and the bytes in use.
    space: Mutex<(u64, u64)>,
}

impl PartialEq for FrameCache {
    fn eq(&self, other: &Self) -> bool {
        self.dir == other.dir
    }
}

impl FrameCache {
    /// A cache in a new directory below `parent` for this process, holding
    /// at most `limit` bytes. Directories of earlier processes are removed.
    #[must_use]
    pub fn new(parent: &Path, limit: u64) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let process = format!("{PREFIX}{}-", std::process::id());
        for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(PREFIX) && !name.starts_with(&process) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        let own = format!("{process}{}", NEXT.fetch_add(1, Ordering::Relaxed));
        Self {
            parent: parent.to_path_buf(),
            dir: parent.join(own),
            space: Mutex::new((limit, 0)),
        }
    }

    /// Twice the size of the input files: the scratch space a stack may use
    /// (ROADMAP §6).
    #[must_use]
    pub fn limit_for(paths: &[PathBuf]) -> u64 {
        2 * paths
            .iter()
            .filter_map(|path| fs::metadata(path).ok())
            .map(|meta| meta.len())
            .sum::<u64>()
    }

    /// The folder the cache's directory is in.
    #[must_use]
    pub fn parent(&self) -> &Path {
        &self.parent
    }

    /// Changes the size limit (frames already stored stay).
    pub fn set_limit(&self, limit: u64) {
        self.space
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0 = limit;
    }

    /// Removes every stored frame (stored results stay).
    pub fn clear(&self) {
        for entry in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|e| e == "frame" || e == "part")
            {
                let _ = fs::remove_file(path);
            }
        }
        self.space
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .1 = 0;
    }

    /// The file of a stored result.
    fn result_file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.result"))
    }

    /// Stores a result image with its source information as `name`, without
    /// loss and outside of the frame limit; false if it cannot be written.
    #[must_use]
    pub fn store(&self, name: &str, image: &Image, info: &SourceInfo) -> bool {
        let integer = exact(image);
        write_file(
            &self.dir,
            &self.result_file(name),
            &header(image, info, integer),
            image,
            integer,
        )
        .is_ok()
    }

    /// A stored result, if it is there and intact.
    #[must_use]
    pub fn fetch(&self, name: &str) -> Option<(Image, SourceInfo)> {
        Self::get(&self.result_file(name))
    }

    /// Removes a stored result.
    pub fn discard(&self, name: &str) {
        let _ = fs::remove_file(self.result_file(name));
    }

    /// The file of a frame: from its path, size, time of change and the
    /// decoding options; `None` if the file cannot be read.
    fn entry(&self, path: &Path, options: DecodeOptions) -> Option<PathBuf> {
        let meta = fs::metadata(path).ok()?;
        let changed = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        let mut hasher = DefaultHasher::new();
        (
            fs::canonicalize(path).ok()?,
            meta.len(),
            changed,
            format!("{options:?}"),
        )
            .hash(&mut hasher);
        Some(self.dir.join(format!("{:016x}.frame", hasher.finish())))
    }

    /// A stored frame, if there is a valid one.
    fn get(file: &Path) -> Option<(Image, SourceInfo)> {
        let mut input = BufReader::new(fs::File::open(file).ok()?);
        let decoded = read_frame(&mut input);
        if decoded.is_none() {
            let _ = fs::remove_file(file);
        }
        decoded
    }

    /// Stores a frame if it fits into the limit; failures only mean it is
    /// not stored.
    fn put(&self, file: &Path, image: &Image, info: &SourceInfo) {
        let integer = exact(image);
        let header = header(image, info, integer);
        let size = header.len() as u64
            + (image.pixel_count() * image.channels() * sample_size(integer)) as u64;
        {
            let mut space = self
                .space
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if space.1 + size > space.0 {
                return;
            }
            space.1 += size;
        }
        if write_file(&self.dir, file, &header, image, integer).is_err() {
            self.space
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .1 -= size;
        }
    }
}

impl Drop for FrameCache {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Writes a header and the samples of `image` to `file` in `dir` (created if
/// needed), through a partial file that is renamed when complete; nothing is
/// left behind on failure.
fn write_file(
    dir: &Path,
    file: &Path,
    header: &[u8],
    image: &Image,
    integer: bool,
) -> std::io::Result<()> {
    let partial = file.with_extension("part");
    let written = fs::create_dir_all(dir)
        .and_then(|()| fs::File::create(&partial))
        .and_then(|out| {
            let mut out = BufWriter::new(out);
            out.write_all(header)?;
            write_samples(&mut out, image, integer)?;
            out.flush()
        })
        .and_then(|()| fs::rename(&partial, file));
    if written.is_err() {
        let _ = fs::remove_file(&partial);
    }
    written
}

/// Loads a frame through `cache` when there is one: a stored copy if there is
/// one, otherwise decoded (and stored).
///
/// # Errors
///
/// As [`load`].
pub fn load_cached(
    path: &Path,
    options: DecodeOptions,
    cache: Option<&FrameCache>,
) -> Result<(Image, SourceInfo)> {
    let Some((cache, file)) = cache.and_then(|c| c.entry(path, options).map(|file| (c, file)))
    else {
        return load(path, options);
    };
    if let Some(frame) = FrameCache::get(&file) {
        return Ok(frame);
    }
    let (image, info) = load(path, options)?;
    cache.put(&file, &image, &info);
    Ok((image, info))
}

/// The value of a 16-bit sample in the working space, as decoders make it.
fn unorm16(value: u16) -> f32 {
    f32::from(value) / 65_535.0
}

/// The 16-bit sample a value came from, if it came from one.
fn sample(value: f32) -> Option<u16> {
    let scaled = (value * 65_535.0).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // checked range
    let sample = (0.0..=65_535.0)
        .contains(&scaled)
        .then_some(scaled as u16)?;
    (unorm16(sample).to_bits() == value.to_bits()).then_some(sample)
}

/// Appends little-endian fields.
struct Writer(Vec<u8>);

impl Writer {
    fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn bytes(&mut self, value: Option<&[u8]>) {
        match value {
            Some(bytes) => {
                self.u32(u32::try_from(bytes.len()).unwrap_or(u32::MAX - 1));
                self.0.extend_from_slice(bytes);
            }
            None => self.u32(u32::MAX),
        }
    }

    fn text(&mut self, value: &str) {
        self.bytes(Some(value.as_bytes()));
    }
}

/// Reads little-endian fields; `None` once the data runs out.
struct Reader<R>(R);

impl<R: Read> Reader<R> {
    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut out = [0; N];
        self.0.read_exact(&mut out).ok()?;
        Some(out)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.array::<1>()?[0])
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.array()?))
    }

    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.array()?))
    }

    /// `None` when the data runs out, `Some(None)` for a missing value.
    #[allow(clippy::option_option)]
    fn bytes(&mut self) -> Option<Option<Vec<u8>>> {
        match self.u32()? {
            u32::MAX => Some(None),
            length => {
                let mut out = Vec::new();
                let read = (&mut self.0)
                    .take(u64::from(length))
                    .read_to_end(&mut out)
                    .ok()?;
                (read == length as usize).then_some(Some(out))
            }
        }
    }

    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()??).ok()
    }
}

const FORMATS: [Format; 5] = [
    Format::Tiff,
    Format::Jpeg,
    Format::Png,
    Format::WebP,
    Format::Raw,
];

/// Bytes per stored sample: 16-bit integers or 32-bit floats.
fn sample_size(integer: bool) -> usize {
    if integer { 2 } else { 4 }
}

/// Values per block of sample data.
const BLOCK: usize = 1 << 16;

/// Whether every value of the image is a 16-bit sample.
fn exact(image: &Image) -> bool {
    image
        .planes()
        .par_iter()
        .all(|plane| plane.par_iter().all(|&v| sample(v).is_some()))
}

/// The size, format and source information of a frame.
fn header(image: &Image, info: &SourceInfo, integer: bool) -> Vec<u8> {
    let mut out = Writer(MAGIC.to_vec());
    for value in [image.width(), image.height(), image.channels()] {
        out.u32(u32::try_from(value).unwrap_or(u32::MAX));
    }
    out.0.push(u8::from(integer));
    let format = FORMATS.iter().position(|&f| f == info.format).unwrap_or(0);
    out.0.extend_from_slice(&[
        u8::try_from(format).unwrap_or(0),
        info.bits_per_sample,
        u8::from(info.float),
        u8::from(info.had_alpha),
        u8::from(info.color == SourceColor::LinearRec2020),
    ]);
    out.u32(u32::from(info.orientation));
    out.bytes(info.icc_profile.as_deref());
    out.bytes(info.exif.as_deref());
    out.0.push(u8::from(info.camera.is_some()));
    if let Some(camera) = &info.camera {
        for text in [&camera.make, &camera.model, &camera.lens] {
            out.text(text);
        }
        for value in [
            camera.iso,
            camera.shutter,
            camera.aperture,
            camera.focal_length,
        ] {
            out.0.extend_from_slice(&value.to_le_bytes());
        }
        out.0.extend_from_slice(&camera.timestamp.to_le_bytes());
    }
    out.0
}

/// Writes the samples plane by plane, block by block: 16-bit integers or
/// 32-bit floats.
fn write_samples(out: &mut impl Write, image: &Image, integer: bool) -> std::io::Result<()> {
    let mut bytes = Vec::with_capacity(BLOCK * 4);
    for plane in image.planes() {
        for block in plane.chunks(BLOCK) {
            bytes.clear();
            for &value in block {
                if integer {
                    bytes.extend_from_slice(&sample(value).unwrap_or(0).to_le_bytes());
                } else {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
            out.write_all(&bytes)?;
        }
    }
    Ok(())
}

/// A frame and its source information, as [`header`] and [`write_samples`]
/// wrote them.
fn read_frame(input: &mut impl Read) -> Option<(Image, SourceInfo)> {
    let mut input = Reader(input);
    (&input.array::<5>()? == MAGIC).then_some(())?;
    let (width, height, channels) = (
        input.u32()? as usize,
        input.u32()? as usize,
        input.u32()? as usize,
    );
    let integer = input.u8()? == 1;
    let [format, bits_per_sample, float, had_alpha, linear] = input.array()?;
    let orientation = u16::try_from(input.u32()?).ok()?;
    let icc_profile = input.bytes()?;
    let exif = input.bytes()?;
    let camera = if input.u8()? == 1 {
        let (make, model, lens) = (input.text()?, input.text()?, input.text()?);
        let (iso, shutter, aperture, focal_length) =
            (input.f32()?, input.f32()?, input.f32()?, input.f32()?);
        let timestamp = i64::from_le_bytes(input.array()?);
        Some(RawMetadata {
            make,
            model,
            lens,
            iso,
            shutter,
            aperture,
            focal_length,
            timestamp,
        })
    } else {
        None
    };
    let info = SourceInfo {
        format: *FORMATS.get(usize::from(format))?,
        bits_per_sample,
        float: float == 1,
        had_alpha: had_alpha == 1,
        icc_profile,
        exif,
        orientation,
        color: if linear == 1 {
            SourceColor::LinearRec2020
        } else {
            SourceColor::Encoded
        },
        camera,
    };
    let pixels = width.checked_mul(height)?;
    pixels.checked_mul(channels)?;
    let size = sample_size(integer);
    let mut bytes = vec![0u8; BLOCK * size];
    let mut planes = Vec::with_capacity(channels);
    for _ in 0..channels {
        let mut plane = Vec::with_capacity(pixels);
        while plane.len() < pixels {
            let count = (pixels - plane.len()).min(BLOCK);
            let block = &mut bytes[..count * size];
            input.0.read_exact(block).ok()?;
            if integer {
                plane.extend(
                    block
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|b| unorm16(u16::from_le_bytes(*b))),
                );
            } else {
                plane.extend(
                    block
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|b| f32::from_le_bytes(*b)),
                );
            }
        }
        planes.push(plane);
    }
    // Nothing may follow.
    (input.0.read(&mut [0u8; 1]).ok()? == 0).then_some(())?;
    let image = Image::from_planes(width, height, planes).ok()?;
    Some((image, info))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(image: &Image, info: &SourceInfo) -> Vec<u8> {
        let integer = exact(image);
        let mut bytes = header(image, info, integer);
        write_samples(&mut bytes, image, integer).unwrap();
        bytes
    }

    fn decode(bytes: &[u8]) -> Option<(Image, SourceInfo)> {
        read_frame(&mut &bytes[..])
    }

    fn info(format: Format, camera: bool) -> SourceInfo {
        SourceInfo {
            format,
            bits_per_sample: 16,
            float: format == Format::Png,
            had_alpha: format == Format::WebP,
            icc_profile: (format == Format::Tiff).then(|| b"icc".to_vec()),
            exif: Some(vec![1, 2, 3]),
            orientation: 6,
            color: if format == Format::Raw {
                SourceColor::LinearRec2020
            } else {
                SourceColor::Encoded
            },
            camera: camera.then(|| RawMetadata {
                make: "Maker".into(),
                model: "Model".into(),
                lens: "Lens".into(),
                iso: 100.0,
                shutter: 0.01,
                aperture: 8.0,
                focal_length: 105.0,
                timestamp: 1_700_000_000,
            }),
        }
    }

    #[test]
    fn frames_round_trip_without_loss() {
        let exact =
            Image::from_planes(3, 2, vec![(0..6).map(|k| unorm16(k * 9000)).collect(); 3]).unwrap();
        let fine = Image::from_planes(2, 2, vec![vec![0.123_456_7, -0.5, 1.5, 0.25]]).unwrap();
        for (index, format) in FORMATS.into_iter().enumerate() {
            let source = info(format, index % 2 == 0);
            for image in [&exact, &fine] {
                let bytes = encode(image, &source);
                let (back, back_info) = decode(&bytes).unwrap();
                assert_eq!(&back, image);
                assert_eq!(back_info, source);
            }
        }
        // 16-bit samples take half the space of floats.
        let integer = encode(&exact, &info(Format::Raw, false)).len();
        assert!(integer < encode(&fine, &info(Format::Raw, false)).len() * 2);
        assert_eq!(sample(unorm16(40_000)), Some(40_000));
        assert_eq!(sample(0.1), None);
        assert_eq!(sample(2.0), None);
        // Damaged or foreign data is no frame.
        let bytes = encode(&exact, &info(Format::Tiff, true));
        for cut in [0, 4, 10, 30, 60, bytes.len() - 1] {
            assert!(decode(&bytes[..cut]).is_none(), "{cut}");
        }
        let mut wrong = bytes.clone();
        wrong[0] = b'X';
        assert!(decode(&wrong).is_none());
        let mut format = encode(&fine, &info(Format::Jpeg, false));
        format[MAGIC.len() + 13] = 9;
        assert!(decode(&format).is_none());
        let mut text = encode(&fine, &info(Format::Raw, true));
        // The first byte of the camera make: not UTF-8.
        let at = text.windows(5).position(|w| w == b"Maker").unwrap();
        text[at] = 0xFF;
        assert!(decode(&text).is_none());
    }

    #[test]
    fn stores_frames_within_the_limit() {
        let parent = tempfile::tempdir().unwrap();
        // A directory left behind by another process goes away.
        let stale = parent.path().join(format!("{PREFIX}1"));
        fs::create_dir_all(&stale).unwrap();
        let file = parent.path().join("frame.tif");
        stackwerk_io::write(
            &file,
            &Image::from_planes(8, 4, vec![vec![0.5; 32]; 3]).unwrap(),
            stackwerk_io::OutputFormat::default(),
            &stackwerk_io::OutputMetadata::default(),
        )
        .unwrap();
        let options = DecodeOptions::default();
        let cache = FrameCache::new(parent.path(), 1 << 20);
        assert!(!stale.exists());
        // Caches of the same process keep each other's directories.
        let sibling = FrameCache::new(parent.path(), 1 << 20);
        load_cached(&file, DecodeOptions::default(), Some(&sibling)).unwrap();
        let _third = FrameCache::new(parent.path(), 0);
        assert!(sibling.dir.exists());
        assert_ne!(sibling, cache);
        assert_eq!(sibling.parent(), parent.path());
        assert_eq!(
            FrameCache::limit_for(&[file.clone(), file.clone()]),
            4 * fs::metadata(&file).unwrap().len()
        );
        let first = load_cached(&file, options, Some(&cache)).unwrap();
        let entry = cache.entry(&file, options).unwrap();
        assert!(entry.exists());
        assert_eq!(load_cached(&file, options, Some(&cache)).unwrap(), first);
        assert_eq!(load_cached(&file, options, None).unwrap(), first);
        // A damaged entry is removed and the frame decoded again.
        fs::write(&entry, b"SWFC1").unwrap();
        assert_eq!(load_cached(&file, options, Some(&cache)).unwrap(), first);
        // Nothing is stored beyond the limit.
        cache.clear();
        cache.set_limit(10);
        load_cached(&file, options, Some(&cache)).unwrap();
        assert!(!entry.exists());
        // A file that cannot be read is an error, with or without a cache.
        let missing = parent.path().join("missing.tif");
        assert!(load_cached(&missing, options, Some(&cache)).is_err());
        // A cache that cannot write keeps nothing and frees its space.
        cache.set_limit(1 << 20);
        let blocked = FrameCache::new(&file, 1 << 20);
        load_cached(&file, options, Some(&blocked)).unwrap();
        assert_eq!(blocked.space.lock().unwrap().1, 0);
        assert_eq!(&cache, &cache);
        let dir = cache.dir.clone();
        load_cached(&file, options, Some(&cache)).unwrap();
        drop(cache);
        assert!(!dir.exists());
    }

    #[test]
    fn stores_results_beside_the_frames() {
        let parent = tempfile::tempdir().unwrap();
        let cache = FrameCache::new(parent.path(), 0);
        let image = Image::from_planes(2, 1, vec![vec![0.25, 1.5]; 3]).unwrap();
        let source = info(Format::Raw, true);
        assert!(cache.store("result-1", &image, &source));
        assert_eq!(
            cache.fetch("result-1"),
            Some((image.clone(), source.clone()))
        );
        // Clearing the frames keeps results; discarding removes them.
        fs::write(cache.dir.join("x.frame"), b"frame").unwrap();
        cache.clear();
        assert!(!cache.dir.join("x.frame").exists());
        assert!(cache.fetch("result-1").is_some());
        cache.discard("result-1");
        assert_eq!(cache.fetch("result-1"), None);
        // A cache in a file cannot store anything.
        let file = parent.path().join("file");
        fs::write(&file, b"").unwrap();
        assert!(!FrameCache::new(&file, 0).store("result-2", &image, &source));
    }
}
