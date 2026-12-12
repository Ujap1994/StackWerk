use std::io::Cursor;

use image_webp::WebPDecoder;

use crate::decode::{MAX_DECODED_BYTES, check_size, from_samples, unorm8};
use crate::{Decoded, Format, IoError, SourceColor, SourceInfo, orientation};

const FORMAT: Format = Format::WebP;

fn err(error: impl std::fmt::Display) -> IoError {
    IoError::decode(FORMAT, error)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, IoError> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(err)?;
    decoder.set_memory_limit(MAX_DECODED_BYTES);
    let (w, h) = decoder.dimensions();
    let size = (w as usize, h as usize);
    check_size(size.0, size.1)?;
    if decoder.is_animated() {
        return Err(IoError::unsupported(FORMAT, "animated images"));
    }
    let had_alpha = decoder.has_alpha();
    let icc_profile = decoder.icc_profile().map_err(err)?;
    let exif = decoder.exif_metadata().map_err(err)?;
    let mut buffer = vec![0; decoder.output_buffer_size().unwrap_or(0)];
    decoder.read_image(&mut buffer).map_err(err)?;
    let per_pixel = if had_alpha { 4 } else { 3 };
    let orientation = exif.as_deref().map_or(1, orientation::from_exif);
    Ok(Decoded {
        image: from_samples(FORMAT, &buffer, size, per_pixel, 3, unorm8)?,
        info: SourceInfo {
            format: FORMAT,
            bits_per_sample: 8,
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
    use crate::testing::{exif_with_orientation, webp_lossless};

    #[test]
    fn decodes_lossless_rgb_and_rgba() {
        let rgb = decode(&webp_lossless(
            2,
            1,
            &[255, 0, 0, 0, 0, 255],
            false,
            None,
            None,
        ))
        .unwrap();
        assert_eq!(rgb.image.plane(0), &[1.0, 0.0]);
        assert!(!rgb.info.had_alpha);
        let rgba = decode(&webp_lossless(1, 1, &[0, 255, 0, 128], true, None, None)).unwrap();
        assert_eq!(
            (rgba.image.plane(1), rgba.info.had_alpha),
            (&[1.0f32][..], true)
        );
    }

    #[test]
    fn reads_metadata_and_orientation() {
        let exif = exif_with_orientation(2);
        let file = webp_lossless(
            2,
            1,
            &[255, 255, 255, 0, 0, 0],
            false,
            Some(b"icc".to_vec()),
            Some(exif),
        );
        let decoded = decode(&file).unwrap();
        assert_eq!(decoded.info.orientation, 2);
        assert_eq!(decoded.image.plane(0), &[0.0, 1.0]);
        assert_eq!(decoded.info.icc_profile, Some(b"icc".to_vec()));
    }

    #[test]
    fn rejects_damaged_and_animated_files() {
        let file = webp_lossless(8, 8, &[3; 192], false, None, None);
        assert!(matches!(decode(&file[..24]), Err(IoError::Decode { .. })));
        assert!(matches!(
            decode(&file[..file.len() - 8]),
            Err(IoError::Decode { .. })
        ));
        assert!(matches!(
            decode(&crate::testing::webp_animated()),
            Err(IoError::Unsupported { .. })
        ));
    }
}
