use std::io::Cursor;

use half::f16;
use tiff::ColorType;
use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;

use crate::decode::{
    MAX_DECODED_BYTES, MAX_METADATA_BYTES, check_size, from_samples, unorm8, unorm16,
};
use crate::{Decoded, Format, IoError, SourceColor, SourceInfo};

const FORMAT: Format = Format::Tiff;

fn err(error: impl std::fmt::Display) -> IoError {
    IoError::decode(FORMAT, error)
}

/// Samples per pixel, color samples to keep, and alpha for a color type.
fn layout(color: ColorType) -> Result<(usize, usize, bool, u8), IoError> {
    match color {
        ColorType::Gray(bits) => Ok((1, 1, false, bits)),
        // Gray with extra samples (usually alpha) is reported as multiband.
        ColorType::Multiband {
            bit_depth,
            num_samples,
        } => Ok((usize::from(num_samples), 1, true, bit_depth)),
        ColorType::RGB(bits) => Ok((3, 3, false, bits)),
        ColorType::RGBA(bits) => Ok((4, 3, true, bits)),
        other => Err(IoError::unsupported(
            FORMAT,
            format!("color type {other:?}"),
        )),
    }
}

/// `true` for DNG files (a classic TIFF whose first directory has a
/// `DNGVersion` tag): they hold RAW data.
pub(crate) fn is_dng(bytes: &[u8]) -> bool {
    const DNG_VERSION: u16 = 50706;
    let little = bytes.starts_with(b"II*\0");
    if !little && !bytes.starts_with(b"MM\0*") {
        return false;
    }
    let u16_at = |at: usize| -> Option<u16> {
        let pair: [u8; 2] = bytes.get(at..at + 2)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let quad: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(quad)
        } else {
            u32::from_be_bytes(quad)
        })
    };
    let Some(ifd) = u32_at(4).map(|offset| offset as usize) else {
        return false;
    };
    let count = u16_at(ifd).map_or(0, usize::from);
    (0..count).any(|i| u16_at(ifd + 2 + 12 * i) == Some(DNG_VERSION))
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, IoError> {
    // Bounded limits: a hostile file must not make the decoder allocate
    // whatever its tags claim.
    let mut limits = Limits::default();
    limits.decoding_buffer_size = MAX_DECODED_BYTES;
    limits.intermediate_buffer_size = MAX_DECODED_BYTES / 8;
    limits.ifd_value_size = MAX_METADATA_BYTES;
    let mut decoder = Decoder::new(Cursor::new(bytes))
        .map_err(err)?
        .with_limits(limits);
    let (w, h) = decoder.dimensions().map_err(err)?;
    let size = (w as usize, h as usize);
    check_size(size.0, size.1)?;
    let (per_pixel, keep, had_alpha, bits) = layout(decoder.colortype().map_err(err)?)?;
    let icc_profile = decoder
        .find_tag(Tag::IccProfile)
        .ok()
        .flatten()
        .and_then(|value| value.into_u8_vec().ok());
    let orientation = decoder
        .find_tag_unsigned::<u16>(Tag::Orientation)
        .ok()
        .flatten()
        .unwrap_or(1);
    let (image, float) = match decoder.read_image().map_err(err)? {
        DecodingResult::U8(data) => (
            from_samples(FORMAT, &data, size, per_pixel, keep, unorm8)?,
            false,
        ),
        DecodingResult::U16(data) => (
            from_samples(FORMAT, &data, size, per_pixel, keep, unorm16)?,
            false,
        ),
        DecodingResult::U32(data) => (
            from_samples(FORMAT, &data, size, per_pixel, keep, |v| {
                (f64::from(v) / f64::from(u32::MAX)) as f32
            })?,
            false,
        ),
        DecodingResult::F16(data) => (
            from_samples(FORMAT, &data, size, per_pixel, keep, f16::to_f32)?,
            true,
        ),
        DecodingResult::F32(data) => (
            from_samples(FORMAT, &data, size, per_pixel, keep, |v| v)?,
            true,
        ),
        DecodingResult::F64(data) => (
            from_samples(FORMAT, &data, size, per_pixel, keep, |v| v as f32)?,
            true,
        ),
        _ => {
            return Err(IoError::unsupported(
                FORMAT,
                "signed or 64-bit integer samples",
            ));
        }
    };
    Ok(Decoded {
        image,
        info: SourceInfo {
            format: FORMAT,
            bits_per_sample: bits,
            float,
            had_alpha,
            icc_profile,
            exif: None,
            orientation,
            color: SourceColor::Encoded,
            camera: None,
        },
    })
}

#[cfg(test)]
mod tests {
    use tiff::encoder::{Compression, DeflateLevel, TiffEncoder, colortype};

    use super::*;
    use crate::decode;
    use crate::testing::{TiffEntry, tiff_raw, tiled_tiff};

    fn encode<C: colortype::ColorType>(width: u32, height: u32, data: &[C::Inner]) -> Vec<u8>
    where
        [C::Inner]: tiff::encoder::TiffValue,
    {
        let mut out = Cursor::new(Vec::new());
        TiffEncoder::new(&mut out)
            .unwrap()
            .write_image::<C>(width, height, data)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn decodes_8_16_and_32_bit_float_rgb() {
        let rgb8 = decode(&encode::<colortype::RGB8>(2, 1, &[255, 0, 51, 0, 255, 0])).unwrap();
        assert_eq!(rgb8.image.plane(2)[0], 0.2);
        assert_eq!((rgb8.info.bits_per_sample, rgb8.info.float), (8, false));

        let rgb16 = decode(&encode::<colortype::RGB16>(1, 1, &[65_535, 0, 32_768])).unwrap();
        assert_eq!(rgb16.image.plane(0), &[1.0]);
        assert!((rgb16.image.plane(2)[0] - 0.5).abs() < 1e-4);
        assert_eq!(rgb16.info.bits_per_sample, 16);

        let float = decode(&encode::<colortype::RGB32Float>(1, 1, &[0.25, 1.5, -0.1])).unwrap();
        assert_eq!(float.image.plane(1), &[1.5]);
        assert_eq!(float.image.plane(2), &[-0.1]);
        assert_eq!((float.info.bits_per_sample, float.info.float), (32, true));
    }

    #[test]
    fn decodes_gray_alpha_and_other_sample_types() {
        let gray = decode(&encode::<colortype::Gray16>(2, 1, &[0, 65_535])).unwrap();
        assert_eq!(gray.image.channels(), 1);
        let rgba = decode(&encode::<colortype::RGBA8>(1, 1, &[255, 255, 255, 0])).unwrap();
        assert_eq!((rgba.image.channels(), rgba.info.had_alpha), (3, true));
        let gray_alpha = decode(&tiff_raw(
            1,
            1,
            &[16, 16],
            &[1, 1],
            1,
            &[255, 255, 0, 0],
            &[TiffEntry::short(338, &[2])],
        ))
        .unwrap();
        assert_eq!(
            (gray_alpha.image.plane(0), gray_alpha.info.had_alpha),
            (&[1.0f32][..], true)
        );
        let u32 = decode(&encode::<colortype::Gray32>(1, 1, &[u32::MAX])).unwrap();
        assert_eq!(u32.image.plane(0), &[1.0]);
        let f64 = decode(&encode::<colortype::Gray64Float>(1, 1, &[0.75])).unwrap();
        assert_eq!(
            (f64.image.plane(0), f64.info.bits_per_sample),
            (&[0.75f32][..], 64)
        );
        let f16_bits = f16::from_f32(0.5).to_bits().to_le_bytes();
        let f16 = decode(&tiff_raw(1, 1, &[16], &[3], 1, &f16_bits, &[])).unwrap();
        assert_eq!((f16.image.plane(0), f16.info.float), (&[0.5f32][..], true));
    }

    #[test]
    fn decodes_every_compression() {
        let data: Vec<u16> = (0..64 * 3).map(|v| (v * 300) as u16).collect();
        for method in [
            Compression::Uncompressed,
            Compression::Lzw,
            Compression::Deflate(DeflateLevel::default()),
            Compression::Packbits,
        ] {
            let mut out = Cursor::new(Vec::new());
            TiffEncoder::new(&mut out)
                .unwrap()
                .with_compression(method)
                .write_image::<colortype::RGB16>(8, 8, &data)
                .unwrap();
            let decoded = decode(&out.into_inner()).unwrap();
            assert_eq!(decoded.image.get(1, 7, 7), unorm16(data[64 * 3 - 2]));
        }
    }

    #[test]
    fn decodes_bigtiff_and_tiles() {
        let mut out = Cursor::new(Vec::new());
        TiffEncoder::new_big(&mut out)
            .unwrap()
            .write_image::<colortype::Gray8>(2, 2, &[0, 51, 102, 255])
            .unwrap();
        assert_eq!(
            decode(&out.into_inner()).unwrap().image.plane(0),
            &[0.0, 0.2, 0.4, 1.0]
        );

        // 20 × 20 gray image in 16 × 16 tiles: value = x + 20 y (mod 256).
        let tiled = decode(&tiled_tiff(20, 20, 16)).unwrap();
        assert_eq!(
            tiled.image.get(0, 19, 19),
            unorm8(((19 + 20 * 19) % 256) as u8)
        );
        assert_eq!(
            tiled.image.get(0, 3, 17),
            unorm8(((3 + 20 * 17) % 256) as u8)
        );
    }

    #[test]
    fn reads_icc_profiles_and_orientation() {
        let profile = b"fake-icc-profile".to_vec();
        let file = tiff_raw(
            2,
            1,
            &[8],
            &[1],
            1,
            &[10, 20],
            &[
                TiffEntry::undefined(34675, &profile),
                TiffEntry::short(274, &[8]),
            ],
        );
        let decoded = decode(&file).unwrap();
        assert_eq!(decoded.info.icc_profile, Some(profile));
        assert_eq!(decoded.info.orientation, 8);
        assert_eq!((decoded.image.width(), decoded.image.height()), (1, 2));
    }

    #[test]
    fn recognizes_dng_files() {
        assert!(is_dng(&crate::testing::synthetic_dng(4, 4, |_, _| 0)));
        assert!(!is_dng(&encode::<colortype::Gray8>(1, 1, &[0])));
        let mut big_endian = b"MM\0*\0\0\0\x08\0\x01".to_vec();
        big_endian.extend_from_slice(&[0xC6, 0x12, 0, 1, 0, 0, 0, 4, 1, 4, 0, 0]);
        assert!(is_dng(&big_endian));
        assert!(!is_dng(b"MM\0*\0\0"));
        assert!(!is_dng(b"II*\0\xff\xff\0\0"));
        assert!(!is_dng(b"GIF89a"));
    }

    #[test]
    fn refuses_absurd_tag_sizes() {
        // An orientation entry that claims billions of values (found by fuzzing).
        let mut file = tiff_raw(1, 1, &[8], &[1], 1, &[0], &[TiffEntry::short(274, &[1])]);
        let ifd = u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize;
        let count = u16::from_le_bytes(file[ifd..ifd + 2].try_into().unwrap()) as usize;
        let entry = (0..count)
            .map(|i| ifd + 2 + 12 * i)
            .find(|&at| file[at..at + 2] == 274u16.to_le_bytes())
            .unwrap();
        file[entry + 2..entry + 4].copy_from_slice(&4u16.to_le_bytes());
        file[entry + 4..entry + 8].copy_from_slice(&3_688_562_689u32.to_le_bytes());
        let decoded = decode(&file).unwrap();
        assert_eq!(decoded.info.orientation, 1);
    }

    #[test]
    fn rejects_unsupported_and_damaged_files() {
        let cmyk = encode::<colortype::CMYK8>(1, 1, &[0, 0, 0, 0]);
        assert!(matches!(decode(&cmyk), Err(IoError::Unsupported { .. })));
        let signed = tiff_raw(1, 1, &[16], &[2], 1, &[1, 0], &[]);
        assert!(matches!(decode(&signed), Err(IoError::Unsupported { .. })));
        assert!(matches!(
            decode(b"II*\0\x08\0\0\0"),
            Err(IoError::Decode { .. })
        ));
        let huge = tiff_raw(100_000, 100_000, &[8], &[1], 1, &[0], &[]);
        assert!(matches!(decode(&huge), Err(IoError::TooLarge { .. })));
        let truncated = tiff_raw(
            4,
            4,
            &[8],
            &[1],
            1,
            &[0, 1],
            &[TiffEntry::long(273, &[100_000])],
        );
        assert!(matches!(decode(&truncated), Err(IoError::Decode { .. })));
        let no_photometric = tiff_raw(1, 1, &[8], &[1], 1, &[0], &[TiffEntry::short(262, &[99])]);
        assert!(decode(&no_photometric).is_err());
    }
}
