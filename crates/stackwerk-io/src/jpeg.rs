use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

use crate::decode::{check_size, from_samples, unorm8};
use crate::{Decoded, Format, IoError, SourceColor, SourceInfo, orientation};

const FORMAT: Format = Format::Jpeg;

/// The largest width or height a JPEG file can declare.
const MAX_DIMENSION: usize = 65_535;

fn err(error: impl std::fmt::Display) -> IoError {
    IoError::decode(FORMAT, error)
}

fn options(colorspace: ColorSpace) -> DecoderOptions {
    DecoderOptions::default()
        .jpeg_set_out_colorspace(colorspace)
        .set_max_width(MAX_DIMENSION)
        .set_max_height(MAX_DIMENSION)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, IoError> {
    let mut probe = JpegDecoder::new_with_options(bytes, options(ColorSpace::RGB));
    probe.decode_headers().map_err(err)?;
    // Grayscale files stay one channel.
    let gray = probe.get_input_colorspace() == Some(ColorSpace::Luma);
    let (colorspace, channels) = if gray {
        (ColorSpace::Luma, 1)
    } else {
        (ColorSpace::RGB, 3)
    };
    let mut decoder = JpegDecoder::new_with_options(bytes, options(colorspace));
    decoder.decode_headers().map_err(err)?;
    let (width, height) = decoder.info().map_or((0, 0), |info| {
        (usize::from(info.width), usize::from(info.height))
    });
    check_size(width, height)?;
    let data = decoder.decode().map_err(err)?;
    let exif = decoder.exif().cloned();
    let orientation = exif.as_deref().map_or(1, orientation::from_exif);
    Ok(Decoded {
        image: from_samples(FORMAT, &data, (width, height), channels, channels, unorm8)?,
        info: SourceInfo {
            format: FORMAT,
            bits_per_sample: 8,
            float: false,
            had_alpha: false,
            icc_profile: decoder.icc_profile(),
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
    use crate::testing::{exif_with_orientation, jpeg_rgb8, with_app_segment};

    #[test]
    fn decodes_rgb_and_applies_orientation() {
        let jpeg = jpeg_rgb8(4, 2, [200, 40, 40]);
        let plain = decode(&jpeg).unwrap();
        assert_eq!((plain.image.width(), plain.image.height()), (4, 2));
        assert!((plain.image.get(0, 1, 1) - 200.0 / 255.0).abs() < 0.03);
        assert_eq!(
            (plain.info.format, plain.info.orientation),
            (Format::Jpeg, 1)
        );
        assert_eq!(plain.info.exif, None);

        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&exif_with_orientation(6));
        let rotated = decode(&with_app_segment(&jpeg, 0xE1, &app1)).unwrap();
        assert_eq!(rotated.info.orientation, 6);
        assert_eq!((rotated.image.width(), rotated.image.height()), (2, 4));
        assert!(rotated.info.exif.is_some());
    }

    #[test]
    fn keeps_gray_files_gray() {
        let gray: Vec<u8> = (0..64).map(|v| v * 4).collect();
        let jpeg = crate::jpeg_encoder::encode((8, 8), 1, &gray, 95, crate::Subsampling::Full, &[]);
        let decoded = decode(&jpeg).unwrap();
        assert_eq!(decoded.image.channels(), 1);
        assert!((decoded.image.get(0, 7, 7) - 252.0 / 255.0).abs() < 0.05);
    }

    #[test]
    fn reads_icc_profiles() {
        let mut app2 = b"ICC_PROFILE\0\x01\x01".to_vec();
        app2.extend_from_slice(b"fake-icc");
        let jpeg = with_app_segment(&jpeg_rgb8(2, 2, [1, 2, 3]), 0xE2, &app2);
        assert_eq!(
            decode(&jpeg).unwrap().info.icc_profile,
            Some(b"fake-icc".to_vec())
        );
    }

    #[test]
    fn rejects_damaged_files() {
        assert!(matches!(
            decode(&[0xFF, 0xD8, 0xFF, 0xD9]),
            Err(IoError::Decode { .. })
        ));
        let jpeg = jpeg_rgb8(16, 16, [9, 9, 9]);
        assert!(matches!(
            decode(&jpeg[..jpeg.len() / 2]),
            Err(IoError::Decode { .. })
        ));
    }
}
