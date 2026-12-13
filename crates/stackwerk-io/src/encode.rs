//! Writing images: 16-bit and 32-bit float TIFF, 8/16-bit PNG, JPEG and
//! linear DNG. Files are written atomically (to a temporary file that is then
//! renamed), so a crash never leaves a half-written result behind.

use std::io::Write;
use std::path::Path;

use flate2::write::ZlibEncoder;
use rayon::prelude::*;
use stackwerk_core::Image;
use stackwerk_libraw::RawMetadata;

use crate::jpeg_encoder::{self, AppSegment, Subsampling};
use crate::tiff_writer::{self, Entry};
use crate::{Format, IoError};

/// Sample format of integer and float outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleDepth {
    /// 8-bit integer.
    Uint8,
    /// 16-bit integer.
    Uint16,
    /// 32-bit IEEE float (values are written as they are, not clamped).
    Float32,
}

/// TIFF compression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TiffCompression {
    /// No compression.
    None,
    /// LZW.
    Lzw,
    /// Deflate (zip), the default.
    #[default]
    Deflate,
}

/// The output format and its options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// TIFF.
    Tiff {
        /// Sample format.
        depth: SampleDepth,
        /// Compression.
        compression: TiffCompression,
    },
    /// PNG (8 or 16 bit; float is written as 16 bit).
    Png {
        /// Sample format.
        depth: SampleDepth,
    },
    /// Baseline JPEG.
    Jpeg {
        /// Quality 1–100.
        quality: u8,
        /// Chroma subsampling.
        subsampling: Subsampling,
    },
    /// Linear DNG (demosaiced, linear Rec. 2020) for RAW-based stacks.
    Dng {
        /// 16-bit integer or 32-bit float samples.
        depth: SampleDepth,
    },
}

impl Default for OutputFormat {
    /// 16-bit TIFF with Deflate compression.
    fn default() -> Self {
        Self::Tiff {
            depth: SampleDepth::Uint16,
            compression: TiffCompression::Deflate,
        }
    }
}

/// Metadata written into the file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OutputMetadata {
    /// ICC profile of the output color space (not used for DNG).
    pub icc_profile: Option<Vec<u8>>,
    /// Raw EXIF data (a TIFF structure) for JPEG and PNG.
    pub exif: Option<Vec<u8>>,
    /// An XMP packet.
    pub xmp: Option<String>,
    /// Camera facts (make, model) for DNG.
    pub camera: Option<RawMetadata>,
}

/// The software name written into files.
const SOFTWARE: &str = concat!("StackWerk ", env!("CARGO_PKG_VERSION"));

#[allow(clippy::cast_sign_loss)] // clamped to 0..1 first
fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[allow(clippy::cast_sign_loss)] // clamped to 0..1 first
fn to_u16(value: f32) -> u16 {
    (value.clamp(0.0, 1.0) * 65_535.0).round() as u16
}

fn color_channels(format: Format, image: &Image) -> Result<usize, IoError> {
    match image.channels() {
        1 | 3 => Ok(image.channels()),
        other => Err(IoError::encode(
            format,
            format!("{other} channels (expected 1 or 3)"),
        )),
    }
}

/// Encodes an image. Integer formats expect values in 0..1 (clamped).
///
/// # Errors
///
/// [`IoError::Encode`] for channel counts other than 1 or 3, sizes the format
/// cannot hold, or encoder failures.
pub fn encode(
    image: &Image,
    format: OutputFormat,
    metadata: &OutputMetadata,
) -> Result<Vec<u8>, IoError> {
    match format {
        OutputFormat::Tiff { depth, compression } => {
            encode_tiff(image, depth, compression, metadata)
        }
        OutputFormat::Png { depth } => encode_png(image, depth, metadata),
        OutputFormat::Jpeg {
            quality,
            subsampling,
        } => encode_jpeg(image, quality, subsampling, metadata),
        OutputFormat::Dng { depth } => encode_dng(image, depth, metadata),
    }
}

/// Encodes an image and writes it atomically to `path`.
///
/// # Errors
///
/// As [`encode`], or [`IoError::Write`].
pub fn write(
    path: &Path,
    image: &Image,
    format: OutputFormat,
    metadata: &OutputMetadata,
) -> Result<(), IoError> {
    let bytes = encode(image, format, metadata)?;
    let write_error = |source| IoError::Write {
        path: path.to_path_buf(),
        source,
    };
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.partial", std::process::id()));
    std::fs::write(&temporary, bytes).map_err(write_error)?;
    std::fs::rename(&temporary, path).map_err(|source| {
        let _ = std::fs::remove_file(&temporary);
        write_error(source)
    })
}

fn dimensions(format: Format, image: &Image) -> Result<(u32, u32), IoError> {
    let convert =
        |value: usize| u32::try_from(value).map_err(|_| IoError::encode(format, "image too large"));
    Ok((convert(image.width())?, convert(image.height())?))
}

/// Uncompressed bytes per TIFF strip (about what other writers use).
const STRIP_BYTES: usize = 1 << 20;

/// Appends row `y` of `image` as TIFF samples (little endian). With
/// `predict`, integer samples are stored as the difference to the same
/// sample of the pixel before (TIFF predictor 2), which compresses better.
fn append_row(out: &mut Vec<u8>, image: &Image, y: usize, depth: SampleDepth, predict: bool) {
    let (w, channels) = (image.width(), image.channels());
    let planes: Vec<&[f32]> = (0..channels)
        .map(|c| &image.plane(c)[y * w..(y + 1) * w])
        .collect();
    let mut last = [0u16; 3];
    for x in 0..w {
        for (c, plane) in planes.iter().enumerate() {
            let value = plane[x];
            match depth {
                SampleDepth::Float32 => out.extend_from_slice(&value.to_le_bytes()),
                SampleDepth::Uint8 => {
                    let sample = u16::from(to_u8(value));
                    let stored = if predict {
                        sample.wrapping_sub(last[c])
                    } else {
                        sample
                    };
                    out.push(stored.to_le_bytes()[0]);
                    last[c] = sample;
                }
                SampleDepth::Uint16 => {
                    let sample = to_u16(value);
                    let stored = if predict {
                        sample.wrapping_sub(last[c])
                    } else {
                        sample
                    };
                    out.extend_from_slice(&stored.to_le_bytes());
                    last[c] = sample;
                }
            }
        }
    }
}

/// Compresses one strip.
fn compress(raw: Vec<u8>, compression: TiffCompression) -> Vec<u8> {
    match compression {
        TiffCompression::None => raw,
        TiffCompression::Lzw => {
            weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
                .encode(&raw)
                .expect("8-bit symbols are always valid")
        }
        TiffCompression::Deflate => {
            let mut encoder = ZlibEncoder::new(Vec::new(), flate2::Compression::new(6));
            encoder
                .write_all(&raw)
                .expect("writing to memory cannot fail");
            encoder.finish().expect("writing to memory cannot fail")
        }
    }
}

/// A baseline TIFF in strips that are encoded and compressed in parallel,
/// straight from the planes of the image.
fn encode_tiff(
    image: &Image,
    depth: SampleDepth,
    compression: TiffCompression,
    metadata: &OutputMetadata,
) -> Result<Vec<u8>, IoError> {
    let channels = color_channels(Format::Tiff, image)?;
    let (width, height) = dimensions(Format::Tiff, image)?;
    let (w, h) = (image.width(), image.height());
    let (bits, format): (u16, u16) = match depth {
        SampleDepth::Uint8 => (8, 1),
        SampleDepth::Uint16 => (16, 1),
        SampleDepth::Float32 => (32, 3),
    };
    let row_bytes = (w * channels * usize::from(bits / 8)).max(1);
    let rows = STRIP_BYTES.div_ceil(row_bytes).min(h.max(1));
    let predict = compression != TiffCompression::None && depth != SampleDepth::Float32;
    let strips: Vec<Vec<u8>> = (0..h.div_ceil(rows))
        .into_par_iter()
        .map(|strip| {
            let mut raw = Vec::with_capacity(rows * row_bytes);
            for y in strip * rows..((strip + 1) * rows).min(h) {
                append_row(&mut raw, image, y, depth, predict);
            }
            compress(raw, compression)
        })
        .collect();
    let counts: Vec<u32> = strips
        .iter()
        .map(|strip| u32::try_from(strip.len()).unwrap_or(u32::MAX))
        .collect();
    let channel_count = u16::try_from(channels).unwrap_or(3);
    let rows_per_strip = u32::try_from(rows).unwrap_or(u32::MAX);
    tiff_writer::write(&strips, |offsets| {
        let mut entries = vec![
            Entry::long(256, &[width]),
            Entry::long(257, &[height]),
            Entry::short(258, &vec![bits; channels]),
            Entry::short(
                259,
                &[match compression {
                    TiffCompression::None => 1,
                    TiffCompression::Lzw => 5,
                    TiffCompression::Deflate => 8,
                }],
            ),
            // Photometric interpretation: black is zero, or RGB.
            Entry::short(262, &[if channels == 1 { 1 } else { 2 }]),
            Entry::long(273, offsets),
            Entry::short(277, &[channel_count]),
            Entry::long(278, &[rows_per_strip]),
            Entry::long(279, &counts),
            Entry::rational(282, &[(1, 1)]),
            Entry::rational(283, &[(1, 1)]),
            // Chunky samples; no absolute resolution unit.
            Entry::short(284, &[1]),
            Entry::short(296, &[1]),
            Entry::ascii(305, SOFTWARE),
            Entry::short(317, &[if predict { 2 } else { 1 }]),
            Entry::short(339, &vec![format; channels]),
        ];
        if let Some(xmp) = &metadata.xmp {
            entries.push(Entry::bytes(700, xmp.as_bytes()));
        }
        if let Some(icc) = &metadata.icc_profile {
            entries.push(Entry::undefined(34_675, icc));
        }
        entries
    })
}

fn encode_png(
    image: &Image,
    depth: SampleDepth,
    metadata: &OutputMetadata,
) -> Result<Vec<u8>, IoError> {
    let channels = color_channels(Format::Png, image)?;
    let (width, height) = dimensions(Format::Png, image)?;
    let err = IoError::encoder::<png::EncodingError>(Format::Png);
    let values = image.to_interleaved();
    let (bit_depth, data): (png::BitDepth, Vec<u8>) = if depth == SampleDepth::Uint8 {
        (
            png::BitDepth::Eight,
            values.iter().map(|&v| to_u8(v)).collect(),
        )
    } else {
        (
            png::BitDepth::Sixteen,
            values
                .iter()
                .flat_map(|&v| to_u16(v).to_be_bytes())
                .collect(),
        )
    };
    let mut out = Vec::new();
    {
        let mut info = png::Info::with_size(width, height);
        info.color_type = if channels == 1 {
            png::ColorType::Grayscale
        } else {
            png::ColorType::Rgb
        };
        info.bit_depth = bit_depth;
        info.icc_profile = metadata.icc_profile.clone().map(Into::into);
        let mut writer = png::Encoder::with_info(&mut out, info)
            .map_err(err)?
            .write_header()
            .map_err(err)?;
        if let Some(exif) = &metadata.exif {
            writer
                .write_chunk(png::chunk::ChunkType(*b"eXIf"), exif)
                .map_err(err)?;
        }
        if let Some(xmp) = &metadata.xmp {
            // An iTXt chunk with the XMP keyword, uncompressed (PNG 1.2, XMP part 3).
            let mut chunk = b"XML:com.adobe.xmp\0\0\0\0\0".to_vec();
            chunk.extend_from_slice(xmp.as_bytes());
            writer
                .write_chunk(png::chunk::ChunkType(*b"iTXt"), &chunk)
                .map_err(err)?;
        }
        writer.write_image_data(&data).map_err(err)?;
    }
    Ok(out)
}

/// `APPn` segments for JPEG metadata: EXIF (APP1), XMP (APP1) and the ICC
/// profile split into chunks (APP2, ICC.1 B.4).
fn jpeg_segments(metadata: &OutputMetadata) -> Result<Vec<AppSegment>, IoError> {
    const MAX_PAYLOAD: usize = 65_533;
    let mut segments = Vec::new();
    if let Some(exif) = &metadata.exif {
        let mut payload = b"Exif\0\0".to_vec();
        payload.extend_from_slice(exif);
        segments.push((0xE1, payload));
    }
    if let Some(xmp) = &metadata.xmp {
        let mut payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
        payload.extend_from_slice(xmp.as_bytes());
        segments.push((0xE1, payload));
    }
    if let Some(icc) = &metadata.icc_profile {
        let chunks: Vec<&[u8]> = icc.chunks(MAX_PAYLOAD - 14).collect();
        let count = u8::try_from(chunks.len())
            .map_err(|_| IoError::encode(Format::Jpeg, "ICC profile too large"))?;
        for (index, chunk) in (1..=count).zip(chunks) {
            let mut payload = b"ICC_PROFILE\0".to_vec();
            payload.extend_from_slice(&[index, count]);
            payload.extend_from_slice(chunk);
            segments.push((0xE2, payload));
        }
    }
    if segments
        .iter()
        .any(|(_, payload)| payload.len() > MAX_PAYLOAD)
    {
        return Err(IoError::encode(
            Format::Jpeg,
            "metadata segment longer than 64 KiB",
        ));
    }
    Ok(segments)
}

fn encode_jpeg(
    image: &Image,
    quality: u8,
    subsampling: Subsampling,
    metadata: &OutputMetadata,
) -> Result<Vec<u8>, IoError> {
    let channels = color_channels(Format::Jpeg, image)?;
    if image.width() > 65_535 || image.height() > 65_535 {
        return Err(IoError::encode(
            Format::Jpeg,
            "JPEG images are at most 65535 pixels wide and high",
        ));
    }
    let samples: Vec<u8> = image.to_interleaved().iter().map(|&v| to_u8(v)).collect();
    let segments = jpeg_segments(metadata)?;
    Ok(jpeg_encoder::encode(
        (image.width(), image.height()),
        channels,
        &samples,
        quality,
        subsampling,
        &segments,
    ))
}

/// XYZ (D65) → linear Rec. 2020, × 10 000 (inverse of ITU-R BT.2020's primaries matrix).
const XYZ_TO_REC2020: [(i32, i32); 9] = [
    (17_167, 10_000),
    (-3_557, 10_000),
    (-2_534, 10_000),
    (-6_667, 10_000),
    (16_165, 10_000),
    (158, 10_000),
    (176, 10_000),
    (-428, 10_000),
    (9_421, 10_000),
];

/// Writes a linear DNG (DNG 1.4, `LinearRaw`): demosaiced RGB in linear
/// Rec. 2020, already white balanced.
fn encode_dng(
    image: &Image,
    depth: SampleDepth,
    metadata: &OutputMetadata,
) -> Result<Vec<u8>, IoError> {
    if image.channels() != 3 {
        return Err(IoError::encode(Format::Raw, "DNG needs RGB"));
    }
    let (width, height) = dimensions(Format::Raw, image)?;
    let float = depth == SampleDepth::Float32;
    let values = image.to_interleaved();
    let bytes_per_row = image.width() * 3 * if float { 4 } else { 2 };
    let rows_per_strip = (1 << 20) / bytes_per_row.max(1) + 1;
    let strips: Vec<Vec<u8>> = values
        .chunks(rows_per_strip * image.width() * 3)
        .map(|chunk| {
            if float {
                chunk.iter().flat_map(|v| v.to_le_bytes()).collect()
            } else {
                chunk
                    .iter()
                    .flat_map(|&v| to_u16(v).to_le_bytes())
                    .collect()
            }
        })
        .collect();
    let counts: Vec<u32> = strips
        .iter()
        .map(|strip| u32::try_from(strip.len()).unwrap_or(u32::MAX))
        .collect();
    let (make, model) = metadata
        .camera
        .as_ref()
        .map_or(("StackWerk", "Linear"), |camera| {
            (camera.make.as_str(), camera.model.as_str())
        });
    let bits = if float { 32 } else { 16 };
    tiff_writer::write(&strips, |offsets| {
        let mut entries = vec![
            Entry::long(254, &[0]),
            Entry::long(256, &[width]),
            Entry::long(257, &[height]),
            Entry::short(258, &[bits, bits, bits]),
            Entry::short(259, &[1]),
            Entry::short(262, &[34892]),
            Entry::ascii(271, make),
            Entry::ascii(272, model),
            Entry::long(273, offsets),
            Entry::short(274, &[1]),
            Entry::short(277, &[3]),
            Entry::long(278, &[u32::try_from(rows_per_strip).unwrap_or(u32::MAX)]),
            Entry::long(279, &counts),
            Entry::short(284, &[1]),
            Entry::ascii(305, SOFTWARE),
            Entry::short(339, &[if float { 3 } else { 1 }; 3]),
            Entry::bytes(50706, &[1, 4, 0, 0]),
            Entry::bytes(50707, &[1, if float { 4 } else { 1 }, 0, 0]),
            Entry::ascii(50708, &format!("{make} {model} (StackWerk)")),
            Entry::srational(50721, &XYZ_TO_REC2020),
            Entry::rational(50728, &[(1, 1), (1, 1), (1, 1)]),
            Entry::srational(50730, &[(0, 1)]),
            Entry::short(50778, &[21]),
        ];
        if !float {
            entries.push(Entry::long(50717, &[65_535, 65_535, 65_535]));
        }
        if let Some(xmp) = &metadata.xmp {
            entries.push(Entry::undefined(700, xmp.as_bytes()));
        }
        entries
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SourceColor, decode, read};

    fn gradient(width: usize, height: usize, channels: usize) -> Image {
        let planes = (0..channels)
            .map(|c| {
                (0..width * height)
                    .map(|i| ((i % width) as f32 / (width - 1) as f32 + c as f32 * 0.1).min(1.0))
                    .collect()
            })
            .collect();
        Image::from_planes(width, height, planes).unwrap()
    }

    fn max_error(a: &Image, b: &Image) -> f32 {
        a.planes()
            .iter()
            .zip(b.planes())
            .flat_map(|(p, q)| p.iter().zip(q).map(|(x, y)| (x - y).abs()))
            .fold(0.0, f32::max)
    }

    #[test]
    fn tiff_round_trips_every_depth_and_compression() {
        let rgb = gradient(17, 5, 3);
        let gray = gradient(9, 4, 1);
        // Several strips of about 1 MB each.
        let large = gradient(700, 700, 3);
        let metadata = OutputMetadata {
            icc_profile: Some(b"icc-profile".to_vec()),
            xmp: Some("<x:xmpmeta/>".to_owned()),
            ..OutputMetadata::default()
        };
        for compression in [
            TiffCompression::None,
            TiffCompression::Lzw,
            TiffCompression::Deflate,
        ] {
            for (depth, tolerance) in [
                (SampleDepth::Uint8, 0.5 / 255.0 + 1e-6),
                (SampleDepth::Uint16, 0.5 / 65_535.0 + 1e-6),
                (SampleDepth::Float32, 0.0),
            ] {
                for image in [&rgb, &gray, &large] {
                    let bytes = encode(image, OutputFormat::Tiff { depth, compression }, &metadata)
                        .unwrap();
                    let decoded = decode(&bytes).unwrap();
                    assert!(
                        max_error(image, &decoded.image) <= tolerance,
                        "{compression:?} {depth:?}"
                    );
                    assert_eq!(
                        decoded.info.icc_profile.as_deref(),
                        Some(&b"icc-profile"[..])
                    );
                }
            }
        }
        let default = encode(&rgb, OutputFormat::default(), &OutputMetadata::default()).unwrap();
        assert_eq!(decode(&default).unwrap().info.bits_per_sample, 16);
    }

    #[test]
    fn float_tiff_keeps_values_outside_0_to_1() {
        let image = Image::from_planes(1, 1, vec![vec![-0.5], vec![2.0], vec![0.25]]).unwrap();
        let format = OutputFormat::Tiff {
            depth: SampleDepth::Float32,
            compression: TiffCompression::Deflate,
        };
        let decoded = decode(&encode(&image, format, &OutputMetadata::default()).unwrap()).unwrap();
        assert_eq!(decoded.image, image);
    }

    #[test]
    fn png_round_trips_8_and_16_bit_with_metadata() {
        let image = gradient(13, 3, 3);
        let metadata = OutputMetadata {
            icc_profile: Some(b"profile".to_vec()),
            exif: Some(crate::testing::exif_with_orientation(1)),
            xmp: Some("<x:xmpmeta/>".to_owned()),
            camera: None,
        };
        let png16 = encode(
            &image,
            OutputFormat::Png {
                depth: SampleDepth::Uint16,
            },
            &metadata,
        )
        .unwrap();
        let decoded = decode(&png16).unwrap();
        assert!(max_error(&image, &decoded.image) < 1e-4);
        assert_eq!(decoded.info.icc_profile.as_deref(), Some(&b"profile"[..]));
        assert!(decoded.info.exif.is_some());
        assert!(png16.windows(17).any(|w| w == b"XML:com.adobe.xmp"));
        let png8 = encode(
            &gradient(4, 4, 1),
            OutputFormat::Png {
                depth: SampleDepth::Uint8,
            },
            &OutputMetadata::default(),
        )
        .unwrap();
        assert_eq!(decode(&png8).unwrap().info.bits_per_sample, 8);
        let float = encode(
            &image,
            OutputFormat::Png {
                depth: SampleDepth::Float32,
            },
            &OutputMetadata::default(),
        )
        .unwrap();
        assert_eq!(decode(&float).unwrap().info.bits_per_sample, 16);
    }

    #[test]
    fn jpeg_carries_metadata() {
        let image = gradient(40, 20, 3);
        let metadata = OutputMetadata {
            icc_profile: Some(vec![7; 70_000]),
            exif: Some(crate::testing::exif_with_orientation(6)),
            xmp: Some("<x:xmpmeta/>".to_owned()),
            camera: None,
        };
        let format = OutputFormat::Jpeg {
            quality: 95,
            subsampling: Subsampling::Full,
        };
        let decoded = decode(&encode(&image, format, &metadata).unwrap()).unwrap();
        assert_eq!(decoded.info.orientation, 6);
        assert_eq!(decoded.info.icc_profile.map(|p| p.len()), Some(70_000));
        let gray = encode(&gradient(8, 8, 1), format, &OutputMetadata::default()).unwrap();
        assert!(decode(&gray).is_ok());
    }

    #[test]
    fn jpeg_rejects_what_it_cannot_hold() {
        let format = OutputFormat::Jpeg {
            quality: 90,
            subsampling: Subsampling::Quarter,
        };
        let wide = Image::new(65_536, 1, 1).unwrap();
        assert!(matches!(
            encode(&wide, format, &OutputMetadata::default()),
            Err(IoError::Encode { .. })
        ));
        let tall = Image::new(1, 65_536, 1).unwrap();
        assert!(encode(&tall, format, &OutputMetadata::default()).is_err());
        let big_exif = OutputMetadata {
            exif: Some(vec![0; 70_000]),
            ..OutputMetadata::default()
        };
        assert!(encode(&gradient(8, 8, 3), format, &big_exif).is_err());
        let huge_icc = OutputMetadata {
            icc_profile: Some(vec![0; 65_519 * 256]),
            ..OutputMetadata::default()
        };
        assert!(encode(&gradient(8, 8, 3), format, &huge_icc).is_err());
    }

    #[test]
    fn rejects_unsupported_channel_counts() {
        let two = Image::new(2, 2, 2).unwrap();
        for format in [
            OutputFormat::default(),
            OutputFormat::Png {
                depth: SampleDepth::Uint16,
            },
            OutputFormat::Jpeg {
                quality: 90,
                subsampling: Subsampling::Full,
            },
            OutputFormat::Dng {
                depth: SampleDepth::Uint16,
            },
        ] {
            let error = encode(&two, format, &OutputMetadata::default()).unwrap_err();
            assert!(matches!(error, IoError::Encode { .. }), "{format:?}");
        }
    }

    #[test]
    fn dng_round_trips_through_libraw() {
        let gray = Image::from_planes(48, 32, vec![vec![0.25; 48 * 32]; 3]).unwrap();
        let camera = RawMetadata {
            make: "Maker".to_owned(),
            model: "Model".to_owned(),
            ..RawMetadata::default()
        };
        for depth in [SampleDepth::Uint16, SampleDepth::Float32] {
            let metadata = OutputMetadata {
                camera: Some(camera.clone()),
                xmp: Some("<x:xmpmeta/>".to_owned()),
                ..OutputMetadata::default()
            };
            let decoded =
                decode(&encode(&gray, OutputFormat::Dng { depth }, &metadata).unwrap()).unwrap();
            assert_eq!(decoded.info.color, SourceColor::LinearRec2020);
            assert_eq!(decoded.info.camera.unwrap().make, "Maker");
            for c in 0..3 {
                let mean = decoded.image.plane(c).iter().sum::<f32>() / (48.0 * 32.0);
                assert!((mean - 0.25).abs() < 0.02, "{depth:?} channel {c}: {mean}");
            }
        }
        let plain = encode(
            &gray,
            OutputFormat::Dng {
                depth: SampleDepth::Uint16,
            },
            &OutputMetadata::default(),
        )
        .unwrap();
        assert_eq!(
            decode(&plain).unwrap().info.camera.unwrap().make,
            "StackWerk"
        );
    }

    #[test]
    fn writes_files_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("result.png");
        let image = gradient(4, 4, 3);
        write(
            &path,
            &image,
            OutputFormat::Png {
                depth: SampleDepth::Uint16,
            },
            &OutputMetadata::default(),
        )
        .unwrap();
        assert!(max_error(&image, &read(&path).unwrap().image) < 1e-4);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);

        let missing = dir.path().join("no-such-folder").join("x.png");
        let error = write(
            &missing,
            &image,
            OutputFormat::Png {
                depth: SampleDepth::Uint8,
            },
            &OutputMetadata::default(),
        );
        assert!(matches!(error, Err(IoError::Write { .. })));
        // Renaming onto a folder fails; the partial file is removed.
        let folder = dir.path().join("taken");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("inside"), b"x").unwrap();
        let error = write(
            &folder,
            &image,
            OutputFormat::Png {
                depth: SampleDepth::Uint8,
            },
            &OutputMetadata::default(),
        );
        assert!(matches!(error, Err(IoError::Write { .. })));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        let error = write(
            &path,
            &Image::new(1, 1, 2).unwrap(),
            OutputFormat::default(),
            &OutputMetadata::default(),
        );
        assert!(matches!(error, Err(IoError::Encode { .. })));
    }

    #[test]
    fn quantizes_with_rounding_and_clamping() {
        assert_eq!(
            (to_u8(-1.0), to_u8(0.5), to_u8(2.0), to_u8(f32::NAN)),
            (0, 128, 255, 0)
        );
        assert_eq!((to_u16(0.0), to_u16(1.0)), (0, 65_535));
    }
}
