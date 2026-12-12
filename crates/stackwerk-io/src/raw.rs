use std::io::Cursor;

use stackwerk_libraw::RawOptions;

use crate::decode::{check_size, from_samples, guarded, unorm16};
use crate::{Decoded, Format, IoError, SourceColor, SourceInfo};

const FORMAT: Format = Format::Raw;

/// Raw EXIF data of TIFF-based RAW files (ARW, NEF, CR2, DNG, …).
fn exif_block(bytes: &[u8]) -> Option<Vec<u8>> {
    exif::Reader::new()
        .read_from_container(&mut Cursor::new(bytes))
        .ok()
        .map(|parsed| parsed.buf().to_vec())
}

pub(crate) fn decode(bytes: &[u8], options: RawOptions) -> Result<Decoded, IoError> {
    let raw = guarded(FORMAT, || {
        stackwerk_libraw::decode(bytes, options).map_err(|error| IoError::decode(FORMAT, error))
    })?;
    check_size(raw.width, raw.height)?;
    Ok(Decoded {
        image: from_samples(FORMAT, &raw.data, (raw.width, raw.height), 3, 3, unorm16)?,
        info: SourceInfo {
            format: FORMAT,
            bits_per_sample: 16,
            float: false,
            had_alpha: false,
            icc_profile: None,
            exif: exif_block(bytes),
            orientation: 1,
            color: SourceColor::LinearRec2020,
            camera: Some(raw.metadata),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::synthetic_dng;
    use crate::{DecodeOptions, Demosaic, decode, decode_with, read, read_with};

    #[test]
    fn decodes_dng_by_content() {
        let decoded = decode(&synthetic_dng(32, 24, |_, _| 20_000)).unwrap();
        assert_eq!(decoded.info.format, Format::Raw);
        assert_eq!((decoded.image.width(), decoded.image.height()), (32, 24));
        assert_eq!(decoded.info.color, SourceColor::LinearRec2020);
        assert_eq!(decoded.info.camera.as_ref().unwrap().make, "StackWerk");
        assert!(decoded.info.exif.is_some());
        let g = decoded.image.plane(1).iter().sum::<f32>() / 768.0;
        assert!((0.15..0.5).contains(&g), "{g}");
    }

    #[test]
    fn decodes_raw_files_by_extension_with_options() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("frame.ARW");
        std::fs::write(&path, synthetic_dng(32, 32, |_, _| 10_000)).unwrap();
        let options = DecodeOptions {
            raw: RawOptions {
                demosaic: Demosaic::Linear,
                half_size: true,
            },
        };
        let half = read_with(&path, options).unwrap();
        assert_eq!((half.image.width(), half.image.height()), (16, 16));
        assert_eq!(read(&path).unwrap().image.width(), 32);
        let decoded = decode_with(&synthetic_dng(32, 32, |_, _| 1), options).unwrap();
        assert_eq!(decoded.image.width(), 16);
    }

    #[test]
    fn reports_damaged_raw_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.nef");
        std::fs::write(&path, b"not a raw file at all").unwrap();
        assert!(matches!(
            read(&path),
            Err(IoError::Decode {
                format: Format::Raw,
                ..
            })
        ));
        assert_eq!(exif_block(b"nothing"), None);
    }
}
