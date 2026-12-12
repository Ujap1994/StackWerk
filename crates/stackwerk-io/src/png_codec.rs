use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Limits, Transformations};

use crate::decode::{MAX_DECODED_BYTES, check_size, from_samples, unorm8, unorm16};
use crate::{Decoded, Format, IoError, SourceColor, SourceInfo, orientation};

const FORMAT: Format = Format::Png;

fn err(error: impl std::fmt::Display) -> IoError {
    IoError::decode(FORMAT, error)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, IoError> {
    let mut decoder = Decoder::new_with_limits(
        Cursor::new(bytes),
        Limits {
            bytes: MAX_DECODED_BYTES,
        },
    );
    // Palette images become RGB, low bit depths 8 bit, transparency alpha.
    decoder.set_transformations(Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(err)?;
    let (w, h) = reader.info().size();
    let size = (w as usize, h as usize);
    check_size(size.0, size.1)?;
    let icc_profile = reader.info().icc_profile.as_ref().map(|p| p.to_vec());
    let exif = reader.info().exif_metadata.as_ref().map(|e| e.to_vec());
    let (color, depth) = reader.output_color_type();
    let (per_pixel, keep, had_alpha) = match color {
        ColorType::Grayscale => (1, 1, false),
        ColorType::GrayscaleAlpha => (2, 1, true),
        ColorType::Rgba => (4, 3, true),
        // RGB; palette images are expanded to RGB above.
        _ => (3, 3, false),
    };
    let mut buffer = vec![0; reader.output_buffer_size().unwrap_or(0)];
    reader.next_frame(&mut buffer).map_err(err)?;
    let (image, bits) = if depth == BitDepth::Sixteen {
        let samples: Vec<u16> = buffer
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect();
        (
            from_samples(FORMAT, &samples, size, per_pixel, keep, unorm16)?,
            16,
        )
    } else {
        (
            from_samples(FORMAT, &buffer, size, per_pixel, keep, unorm8)?,
            8,
        )
    };
    let orientation = exif.as_deref().map_or(1, orientation::from_exif);
    Ok(Decoded {
        image,
        info: SourceInfo {
            format: FORMAT,
            bits_per_sample: bits,
            float: false,
            had_alpha,
            icc_profile,
            exif,
            orientation,
            color: SourceColor::Encoded,
            camera: None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode;
    use crate::testing::{exif_with_orientation, png_bytes, png_rgb8};

    #[test]
    fn decodes_8_and_16_bit() {
        let rgb8 = decode(&png_rgb8(1, 1, &[255, 128, 0], None)).unwrap();
        assert_eq!(rgb8.image.plane(0), &[1.0]);
        assert_eq!((rgb8.info.bits_per_sample, rgb8.info.had_alpha), (8, false));

        let rgb16 = decode(&png_bytes(
            1,
            1,
            ColorType::Rgb,
            BitDepth::Sixteen,
            &[255, 255, 0, 0, 128, 0],
            None,
            None,
        ))
        .unwrap();
        assert_eq!(rgb16.image.plane(0), &[1.0]);
        assert_eq!(rgb16.image.plane(2), &[unorm16(0x8000)]);
        assert_eq!(rgb16.info.bits_per_sample, 16);
    }

    #[test]
    fn decodes_gray_alpha_and_palette() {
        let gray = decode(&png_bytes(
            2,
            1,
            ColorType::Grayscale,
            BitDepth::Eight,
            &[0, 255],
            None,
            None,
        ))
        .unwrap();
        assert_eq!(
            (gray.image.channels(), gray.image.plane(0)),
            (1, &[0.0f32, 1.0][..])
        );
        let gray_alpha = decode(&png_bytes(
            1,
            1,
            ColorType::GrayscaleAlpha,
            BitDepth::Eight,
            &[255, 0],
            None,
            None,
        ))
        .unwrap();
        assert_eq!(
            (gray_alpha.image.channels(), gray_alpha.info.had_alpha),
            (1, true)
        );
        let rgba = decode(&png_bytes(
            1,
            1,
            ColorType::Rgba,
            BitDepth::Eight,
            &[1, 2, 3, 4],
            None,
            None,
        ))
        .unwrap();
        assert_eq!((rgba.image.channels(), rgba.info.had_alpha), (3, true));
        let palette = decode(&png_bytes(
            2,
            1,
            ColorType::Indexed,
            BitDepth::Eight,
            &[0, 1],
            Some(&[255, 0, 0, 0, 0, 255]),
            None,
        ))
        .unwrap();
        assert_eq!(palette.image.plane(0), &[1.0, 0.0]);
        assert_eq!(palette.image.plane(2), &[0.0, 1.0]);
    }

    #[test]
    fn reads_metadata_and_orientation() {
        let exif = exif_with_orientation(3);
        let png = png_rgb8(2, 1, &[255, 255, 255, 0, 0, 0], Some(&exif));
        let decoded = decode(&png).unwrap();
        assert_eq!(decoded.info.orientation, 3);
        assert_eq!(decoded.image.plane(0), &[0.0, 1.0]);
        assert_eq!(decoded.info.exif.as_deref(), Some(&exif[..]));
        assert_eq!(decoded.info.icc_profile, None);
    }

    #[test]
    fn rejects_damaged_files() {
        let png = png_rgb8(4, 4, &[7; 48], None);
        assert!(matches!(decode(&png[..20]), Err(IoError::Decode { .. })));
        assert!(matches!(
            decode(&png[..png.len() - 20]),
            Err(IoError::Decode { .. })
        ));
    }
}
