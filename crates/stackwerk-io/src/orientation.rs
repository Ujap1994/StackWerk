//! EXIF orientation: cameras store pictures as the sensor saw them and record
//! how to turn them for display. StackWerk applies the orientation when it
//! decodes a file, so all frames of a stack are upright.

use stackwerk_core::Image;

/// Applies EXIF orientation `orientation` (1 to 8). Unknown values leave the
/// image unchanged.
///
/// # Panics
///
/// Never: the turned image has the same number of pixels.
#[must_use]
pub fn apply(image: Image, orientation: u16) -> Image {
    if !(2..=8).contains(&orientation) {
        return image;
    }
    let (w, h) = (image.width(), image.height());
    let swap = orientation >= 5;
    let (out_w, out_h) = if swap { (h, w) } else { (w, h) };
    // Source pixel for output pixel (x, y).
    let source = |x: usize, y: usize| -> (usize, usize) {
        match orientation {
            2 => (w - 1 - x, y),
            3 => (w - 1 - x, h - 1 - y),
            4 => (x, h - 1 - y),
            5 => (y, x),
            6 => (y, h - 1 - x),
            7 => (w - 1 - y, h - 1 - x),
            _ => (w - 1 - y, x),
        }
    };
    let planes = image
        .planes()
        .iter()
        .map(|plane| {
            let mut out = Vec::with_capacity(plane.len());
            for y in 0..out_h {
                for x in 0..out_w {
                    let (sx, sy) = source(x, y);
                    out.push(plane[sy * w + sx]);
                }
            }
            out
        })
        .collect();
    Image::from_planes(out_w, out_h, planes).expect("same number of pixels")
}

/// Reads the orientation from raw EXIF data (a TIFF structure, optionally
/// preceded by `Exif\0\0`). Returns 1 when there is none.
#[must_use]
pub fn from_exif(exif: &[u8]) -> u16 {
    let data = exif.strip_prefix(b"Exif\0\0").unwrap_or(exif);
    exif::Reader::new()
        .read_raw(data.to_vec())
        .ok()
        .and_then(|parsed| {
            parsed
                .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
                .and_then(|field| field.value.get_uint(0))
        })
        .and_then(|value| u16::try_from(value).ok())
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::exif_with_orientation;

    /// 3 × 2 image:
    /// 1 2 3
    /// 4 5 6
    fn sample() -> Image {
        Image::from_planes(3, 2, vec![vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]]).unwrap()
    }

    fn turned(orientation: u16) -> (usize, usize, Vec<f32>) {
        let image = apply(sample(), orientation);
        (image.width(), image.height(), image.plane(0).to_vec())
    }

    #[test]
    fn applies_all_eight_orientations() {
        assert_eq!(turned(1), (3, 2, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]));
        assert_eq!(turned(2), (3, 2, vec![3.0, 2.0, 1.0, 6.0, 5.0, 4.0]));
        assert_eq!(turned(3), (3, 2, vec![6.0, 5.0, 4.0, 3.0, 2.0, 1.0]));
        assert_eq!(turned(4), (3, 2, vec![4.0, 5.0, 6.0, 1.0, 2.0, 3.0]));
        assert_eq!(turned(5), (2, 3, vec![1.0, 4.0, 2.0, 5.0, 3.0, 6.0]));
        assert_eq!(turned(6), (2, 3, vec![4.0, 1.0, 5.0, 2.0, 6.0, 3.0]));
        assert_eq!(turned(7), (2, 3, vec![6.0, 3.0, 5.0, 2.0, 4.0, 1.0]));
        assert_eq!(turned(8), (2, 3, vec![3.0, 6.0, 2.0, 5.0, 1.0, 4.0]));
        assert_eq!(turned(0), turned(1));
        assert_eq!(turned(9), turned(1));
    }

    #[test]
    fn reads_the_orientation_from_exif() {
        let exif = exif_with_orientation(6);
        assert_eq!(from_exif(&exif), 6);
        let mut prefixed = b"Exif\0\0".to_vec();
        prefixed.extend_from_slice(&exif);
        assert_eq!(from_exif(&prefixed), 6);
        assert_eq!(from_exif(b"garbage"), 1);
        assert_eq!(from_exif(&crate::testing::exif_without_orientation()), 1);
        assert_eq!(
            from_exif(&crate::testing::exif_with_long_orientation(70_000)),
            1
        );
    }
}
