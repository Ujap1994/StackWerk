use std::ffi::OsStr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use stackwerk_core::Image;
use stackwerk_libraw::{RawMetadata, RawOptions};

use crate::{Format, IoError, jpeg, orientation, png_codec, raw, tiff_codec, webp};

/// The largest image StackWerk decodes: 500 megapixels (far above any camera
/// today). Larger declared sizes are rejected before memory is allocated.
pub const MAX_PIXELS: usize = 500_000_000;

/// The most memory a decoder may use for the decoded samples of one image
/// (4 GiB). A failed allocation would end the process, so every decoder
/// enforces a limit instead of trusting the sizes a file declares.
pub const MAX_DECODED_BYTES: usize = 4 << 30;

/// The most memory one metadata value (ICC profile, tag array) may use (16 MiB).
pub const MAX_METADATA_BYTES: usize = 16 << 20;

/// A decoded image and what the file said about it.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    /// Pixel values, normalized to 0..1, upright (EXIF orientation applied),
    /// with one channel (gray) or three (RGB). Alpha is dropped.
    pub image: Image,
    /// Facts about the source file.
    pub info: SourceInfo,
}

/// How the decoded values relate to light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceColor {
    /// Values as stored in the file: described by the ICC profile if there
    /// is one, otherwise assumed to be sRGB.
    Encoded,
    /// Linear light in Rec. 2020 primaries (RAW files).
    LinearRec2020,
}

/// Options for decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DecodeOptions {
    /// Demosaicing and size of RAW files.
    pub raw: RawOptions,
}

/// Facts about a decoded file.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceInfo {
    /// The file format.
    pub format: Format,
    /// Bits per sample in the file (8, 16, 32 or 64).
    pub bits_per_sample: u8,
    /// `true` if the samples are floating point.
    pub float: bool,
    /// `true` if the file had an alpha channel (dropped when decoding).
    pub had_alpha: bool,
    /// The embedded ICC color profile.
    pub icc_profile: Option<Vec<u8>>,
    /// Raw EXIF data (a TIFF structure), if the file has it.
    pub exif: Option<Vec<u8>>,
    /// The EXIF orientation that was applied (1 = none).
    pub orientation: u16,
    /// How the values relate to light.
    pub color: SourceColor,
    /// Camera and exposure facts (RAW files).
    pub camera: Option<RawMetadata>,
}

/// Reads and decodes an image file.
///
/// # Errors
///
/// [`IoError::Read`] if the file cannot be read, otherwise as [`decode`].
pub fn read(path: &Path) -> Result<Decoded, IoError> {
    read_with(path, DecodeOptions::default())
}

/// Reads and decodes an image file with options. Files with a RAW extension
/// (see [`Format::is_raw_extension`]) are decoded with LibRaw.
///
/// # Errors
///
/// [`IoError::Read`] if the file cannot be read, otherwise as [`decode_with`].
pub fn read_with(path: &Path, options: DecodeOptions) -> Result<Decoded, IoError> {
    let bytes = std::fs::read(path).map_err(|source| IoError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let is_raw = path
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(Format::is_raw_extension);
    if is_raw {
        return raw::decode(&bytes, options.raw);
    }
    decode_with(&bytes, options)
}

/// Decodes an image from memory.
///
/// # Errors
///
/// [`IoError::UnknownFormat`], or the format's decode, unsupported or
/// too-large error.
pub fn decode(bytes: &[u8]) -> Result<Decoded, IoError> {
    decode_with(bytes, DecodeOptions::default())
}

/// Decodes an image from memory with options. DNG files are recognized by
/// their content; other RAW formats need [`read_with`] (their extension).
///
/// # Errors
///
/// As [`decode`].
pub fn decode_with(bytes: &[u8], options: DecodeOptions) -> Result<Decoded, IoError> {
    let format = Format::detect(bytes).ok_or(IoError::UnknownFormat)?;
    if format == Format::Tiff && tiff_codec::is_dng(bytes) {
        return raw::decode(bytes, options.raw);
    }
    let mut decoded = guarded(format, || match format {
        Format::Tiff | Format::Raw => tiff_codec::decode(bytes),
        Format::Jpeg => jpeg::decode(bytes),
        Format::Png => png_codec::decode(bytes),
        Format::WebP => webp::decode(bytes),
    })?;
    decoded.image = orientation::apply(decoded.image, decoded.info.orientation);
    Ok(decoded)
}

/// Runs a decoder and turns a panic inside a third-party decoder into an
/// error, so a hostile file can never take the engine down.
pub(crate) fn guarded<T>(
    format: Format,
    work: impl FnOnce() -> Result<T, IoError>,
) -> Result<T, IoError> {
    catch_unwind(AssertUnwindSafe(work))
        .unwrap_or_else(|_| Err(IoError::decode(format, "the decoder failed on this file")))
}

/// Rejects images that are empty or larger than [`MAX_PIXELS`].
pub(crate) fn check_size(width: usize, height: usize) -> Result<(), IoError> {
    if width == 0 || height == 0 || width.saturating_mul(height) > MAX_PIXELS {
        return Err(IoError::TooLarge { width, height });
    }
    Ok(())
}

/// Builds an image from interleaved samples: keeps the first `keep` of
/// `per_pixel` samples of each pixel (dropping alpha) and converts them.
pub(crate) fn from_samples<T: Copy>(
    format: Format,
    samples: &[T],
    (width, height): (usize, usize),
    per_pixel: usize,
    keep: usize,
    convert: impl Fn(T) -> f32,
) -> Result<Image, IoError> {
    let pixels = width * height;
    if samples.len() < pixels * per_pixel {
        return Err(IoError::decode(format, "the image data is truncated"));
    }
    let planes = (0..keep)
        .map(|c| {
            samples
                .iter()
                .skip(c)
                .step_by(per_pixel)
                .take(pixels)
                .map(|&v| convert(v))
                .collect()
        })
        .collect();
    Image::from_planes(width, height, planes).map_err(|error| IoError::decode(format, error))
}

/// 8-bit sample → 0..1.
pub(crate) fn unorm8(v: u8) -> f32 {
    f32::from(v) / 255.0
}

/// 16-bit sample → 0..1.
pub(crate) fn unorm16(v: u16) -> f32 {
    f32::from(v) / 65_535.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::png_rgb8;

    #[test]
    fn rejects_unknown_data_and_missing_files() {
        assert!(matches!(decode(b"GIF89a"), Err(IoError::UnknownFormat)));
        let missing = Path::new("/definitely/not/here.tif");
        assert!(matches!(read(missing), Err(IoError::Read { .. })));
    }

    #[test]
    fn reads_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.png");
        std::fs::write(&path, png_rgb8(2, 1, &[255, 0, 0, 0, 0, 255], None)).unwrap();
        let decoded = read(&path).unwrap();
        assert_eq!(decoded.image.plane(0), &[1.0, 0.0]);
        assert_eq!(decoded.image.plane(2), &[0.0, 1.0]);
    }

    #[test]
    fn turns_decoder_panics_into_errors() {
        let result: Result<(), IoError> = guarded(Format::Tiff, || panic!("bug in a decoder"));
        assert_eq!(
            result.unwrap_err().to_string(),
            "damaged or unreadable TIFF file: the decoder failed on this file"
        );
        assert_eq!(guarded(Format::Png, || Ok(7)).unwrap(), 7);
    }

    #[test]
    fn survives_corrupted_files() {
        use crate::testing::{jpeg_rgb8, tiled_tiff, webp_lossless};
        let originals = [
            png_rgb8(8, 8, &[90; 192], None),
            jpeg_rgb8(16, 16, [10, 200, 30]),
            tiled_tiff(20, 20, 16),
            webp_lossless(8, 8, &[60; 192], false, None, None),
        ];
        // xorshift: deterministic pseudo-random corruption.
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for original in &originals {
            for _ in 0..400 {
                let mut bytes = original.clone();
                for _ in 0..=(next() % 8) {
                    let index = (next() as usize) % bytes.len();
                    bytes[index] = next() as u8;
                }
                if next() % 4 == 0 {
                    bytes.truncate((next() as usize) % bytes.len());
                }
                // Any result is fine; it must not panic or hang.
                let _ = decode(&bytes);
            }
        }
    }

    #[test]
    fn checks_sizes() {
        assert!(check_size(7008, 4672).is_ok());
        assert!(matches!(check_size(0, 5), Err(IoError::TooLarge { .. })));
        assert!(check_size(5, 0).is_err());
        assert!(check_size(100_000, 100_000).is_err());
        assert!(check_size(usize::MAX, usize::MAX).is_err());
    }

    #[test]
    fn converts_samples() {
        let image = from_samples(
            Format::Png,
            &[1u8, 2, 3, 9, 4, 5, 6, 9],
            (2, 1),
            4,
            3,
            f32::from,
        )
        .unwrap();
        assert_eq!(image.plane(0), &[1.0, 4.0]);
        assert_eq!(image.plane(2), &[3.0, 6.0]);
        let short = from_samples(Format::Png, &[1u8, 2, 3], (2, 1), 3, 3, f32::from);
        assert!(matches!(short, Err(IoError::Decode { .. })));
        assert_eq!(unorm8(255), 1.0);
        assert_eq!(unorm16(65_535), 1.0);
        assert_eq!(unorm16(0), 0.0);
    }
}
