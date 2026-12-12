//! Planar 32-bit float images.
//!
//! Every channel is stored in its own contiguous plane (`planes[c][y * width + x]`).
//! The engine processes images in linear light; values are not clamped, so
//! intermediate results may leave the 0..1 range.

use thiserror::Error;

/// Problems when creating an image.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImageError {
    /// Width, height or channel count is zero.
    #[error("an image needs at least one pixel and one channel")]
    Empty,
    /// The image would not fit into memory addresses.
    #[error("an image of {width} × {height} × {channels} is too large")]
    TooLarge {
        /// Requested width.
        width: usize,
        /// Requested height.
        height: usize,
        /// Requested channel count.
        channels: usize,
    },
    /// A plane or buffer has the wrong number of values.
    #[error("expected {expected} values, found {found}")]
    WrongLength {
        /// Values needed.
        expected: usize,
        /// Values given.
        found: usize,
    },
}

/// A rectangle in pixel coordinates. `x` and `y` may be negative (for tile
/// aprons that reach beyond the image border).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect {
    /// Left edge.
    pub x: isize,
    /// Top edge.
    pub y: isize,
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
}

impl Rect {
    /// A rectangle from its position and size.
    #[must_use]
    pub const fn new(x: isize, y: isize, width: usize, height: usize) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// A planar 32-bit float image with one or more channels.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    width: usize,
    height: usize,
    planes: Vec<Vec<f32>>,
}

/// Number of values of one plane, or an error for empty or huge sizes.
fn plane_len(width: usize, height: usize, channels: usize) -> Result<usize, ImageError> {
    if width == 0 || height == 0 || channels == 0 {
        return Err(ImageError::Empty);
    }
    width
        .checked_mul(height)
        .and_then(|len| len.checked_mul(channels)?.checked_mul(4).map(|_| len))
        .ok_or(ImageError::TooLarge {
            width,
            height,
            channels,
        })
}

impl Image {
    /// A black image.
    ///
    /// # Errors
    ///
    /// [`ImageError::Empty`] or [`ImageError::TooLarge`].
    pub fn new(width: usize, height: usize, channels: usize) -> Result<Self, ImageError> {
        let len = plane_len(width, height, channels)?;
        Ok(Self {
            width,
            height,
            planes: vec![vec![0.0; len]; channels],
        })
    }

    /// An image from its planes (one `Vec` per channel).
    ///
    /// # Errors
    ///
    /// [`ImageError::Empty`], [`ImageError::TooLarge`] or
    /// [`ImageError::WrongLength`] if a plane does not have `width × height` values.
    pub fn from_planes(
        width: usize,
        height: usize,
        planes: Vec<Vec<f32>>,
    ) -> Result<Self, ImageError> {
        let len = plane_len(width, height, planes.len())?;
        if let Some(plane) = planes.iter().find(|plane| plane.len() != len) {
            return Err(ImageError::WrongLength {
                expected: len,
                found: plane.len(),
            });
        }
        Ok(Self {
            width,
            height,
            planes,
        })
    }

    /// An image from interleaved values (`RGBRGB…`).
    ///
    /// # Errors
    ///
    /// As [`Image::from_planes`]; `data` must hold `width × height × channels` values.
    pub fn from_interleaved(
        width: usize,
        height: usize,
        channels: usize,
        data: &[f32],
    ) -> Result<Self, ImageError> {
        let len = plane_len(width, height, channels)?;
        if data.len() != len * channels {
            return Err(ImageError::WrongLength {
                expected: len * channels,
                found: data.len(),
            });
        }
        let planes = (0..channels)
            .map(|c| data.iter().skip(c).step_by(channels).copied().collect())
            .collect();
        Ok(Self {
            width,
            height,
            planes,
        })
    }

    /// The values interleaved (`RGBRGB…`).
    #[must_use]
    pub fn to_interleaved(&self) -> Vec<f32> {
        let mut data = Vec::with_capacity(self.pixel_count() * self.channels());
        for i in 0..self.pixel_count() {
            data.extend(self.planes.iter().map(|plane| plane[i]));
        }
        data
    }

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
        self.planes.len()
    }

    /// Number of pixels (`width × height`).
    #[must_use]
    pub fn pixel_count(&self) -> usize {
        self.width * self.height
    }

    /// Memory used by the pixel values in bytes.
    #[must_use]
    pub fn byte_size(&self) -> usize {
        self.pixel_count() * self.channels() * size_of::<f32>()
    }

    /// One channel plane.
    ///
    /// # Panics
    ///
    /// If `channel` does not exist.
    #[must_use]
    pub fn plane(&self, channel: usize) -> &[f32] {
        &self.planes[channel]
    }

    /// One channel plane, writable.
    ///
    /// # Panics
    ///
    /// If `channel` does not exist.
    pub fn plane_mut(&mut self, channel: usize) -> &mut [f32] {
        &mut self.planes[channel]
    }

    /// All planes.
    #[must_use]
    pub fn planes(&self) -> &[Vec<f32>] {
        &self.planes
    }

    /// Takes the planes out of the image.
    #[must_use]
    pub fn into_planes(self) -> Vec<Vec<f32>> {
        self.planes
    }

    /// The value of one channel at one pixel.
    ///
    /// # Panics
    ///
    /// If the channel or the pixel is outside the image.
    #[must_use]
    pub fn get(&self, channel: usize, x: usize, y: usize) -> f32 {
        assert!(x < self.width && y < self.height, "pixel outside the image");
        self.planes[channel][y * self.width + x]
    }

    /// Sets the value of one channel at one pixel.
    ///
    /// # Panics
    ///
    /// If the channel or the pixel is outside the image.
    pub fn set(&mut self, channel: usize, x: usize, y: usize, value: f32) {
        assert!(x < self.width && y < self.height, "pixel outside the image");
        self.planes[channel][y * self.width + x] = value;
    }

    /// Copies a region. Parts of `rect` outside the image repeat the nearest
    /// edge pixel (clamp-to-edge), which is what filters and pyramids need at
    /// tile borders.
    ///
    /// # Panics
    ///
    /// If `rect` is empty.
    #[must_use]
    pub fn region(&self, rect: Rect) -> Self {
        assert!(rect.width > 0 && rect.height > 0, "empty region");
        let clamp = |value: isize, size: usize| -> usize {
            usize::try_from(value).map_or(0, |v| v.min(size - 1))
        };
        let columns: Vec<usize> = (0..rect.width)
            .map(|dx| clamp(rect.x + dx.cast_signed(), self.width))
            .collect();
        let planes = self
            .planes
            .iter()
            .map(|plane| {
                let mut out = Vec::with_capacity(rect.width * rect.height);
                for dy in 0..rect.height {
                    let row = clamp(rect.y + dy.cast_signed(), self.height) * self.width;
                    out.extend(columns.iter().map(|&x| plane[row + x]));
                }
                out
            })
            .collect();
        Self {
            width: rect.width,
            height: rect.height,
            planes,
        }
    }

    /// Copies `source`'s pixels inside `from` (in `source` coordinates) to
    /// this image with the top-left corner at (`x`, `y`).
    ///
    /// # Panics
    ///
    /// If the channel counts differ or a rectangle leaves its image.
    pub fn paste(&mut self, source: &Self, from: Rect, x: usize, y: usize) {
        assert_eq!(self.channels(), source.channels(), "channel counts differ");
        let (fx, fy) = (
            usize::try_from(from.x).expect("source rectangle starts left of the image"),
            usize::try_from(from.y).expect("source rectangle starts above the image"),
        );
        assert!(
            fx + from.width <= source.width && fy + from.height <= source.height,
            "source rectangle leaves the source image"
        );
        assert!(
            x + from.width <= self.width && y + from.height <= self.height,
            "target rectangle leaves the image"
        );
        for (target, plane) in self.planes.iter_mut().zip(&source.planes) {
            for row in 0..from.height {
                let src = (fy + row) * source.width + fx;
                let dst = (y + row) * self.width + x;
                target[dst..dst + from.width].copy_from_slice(&plane[src..src + from.width]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(width: usize, height: usize, channels: usize) -> Image {
        let data: Vec<f32> = (0..width * height * channels).map(|v| v as f32).collect();
        Image::from_interleaved(width, height, channels, &data).unwrap()
    }

    #[test]
    fn creates_black_images() {
        let image = Image::new(3, 2, 4).unwrap();
        assert_eq!((image.width(), image.height(), image.channels()), (3, 2, 4));
        assert_eq!(image.pixel_count(), 6);
        assert_eq!(image.byte_size(), 96);
        assert!(image.planes().iter().all(|p| p.iter().all(|&v| v == 0.0)));
    }

    #[test]
    fn rejects_empty_and_huge_sizes() {
        assert_eq!(Image::new(0, 1, 1), Err(ImageError::Empty));
        assert_eq!(Image::new(1, 0, 1), Err(ImageError::Empty));
        assert_eq!(Image::new(1, 1, 0), Err(ImageError::Empty));
        let huge = Image::new(usize::MAX, 2, 1).unwrap_err();
        assert!(matches!(huge, ImageError::TooLarge { .. }));
        assert!(Image::new(usize::MAX / 4, 1, 2).is_err());
        assert_eq!(
            huge.to_string(),
            format!("an image of {} × 2 × 1 is too large", usize::MAX)
        );
        assert_eq!(
            ImageError::Empty.to_string(),
            "an image needs at least one pixel and one channel"
        );
    }

    #[test]
    fn converts_between_planar_and_interleaved() {
        let image = ramp(2, 2, 3);
        assert_eq!(image.plane(0), &[0.0, 3.0, 6.0, 9.0]);
        assert_eq!(image.plane(2), &[2.0, 5.0, 8.0, 11.0]);
        let data: Vec<f32> = (0..12).map(|v| v as f32).collect();
        assert_eq!(image.to_interleaved(), data);
        assert_eq!(
            Image::from_interleaved(2, 2, 3, &data[..11]),
            Err(ImageError::WrongLength {
                expected: 12,
                found: 11
            })
        );
        assert!(Image::from_interleaved(0, 2, 3, &data).is_err());
    }

    #[test]
    fn checks_planes() {
        let image = Image::from_planes(2, 1, vec![vec![1.0, 2.0], vec![3.0, 4.0]]).unwrap();
        assert_eq!(
            image.clone().into_planes(),
            vec![vec![1.0, 2.0], vec![3.0, 4.0]]
        );
        let error = Image::from_planes(2, 1, vec![vec![1.0, 2.0], vec![3.0]]).unwrap_err();
        assert_eq!(error.to_string(), "expected 2 values, found 1");
        assert_eq!(Image::from_planes(2, 1, vec![]), Err(ImageError::Empty));
    }

    #[test]
    fn reads_and_writes_pixels() {
        let mut image = Image::new(3, 2, 1).unwrap();
        image.set(0, 2, 1, 0.5);
        assert_eq!(image.get(0, 2, 1), 0.5);
        image.plane_mut(0)[0] = 0.25;
        assert_eq!(image.get(0, 0, 0), 0.25);
    }

    #[test]
    #[should_panic(expected = "pixel outside the image")]
    fn get_outside_panics() {
        let _ = Image::new(2, 2, 1).unwrap().get(0, 2, 0);
    }

    #[test]
    #[should_panic(expected = "pixel outside the image")]
    fn get_below_panics() {
        let _ = Image::new(2, 2, 1).unwrap().get(0, 0, 2);
    }

    #[test]
    #[should_panic(expected = "pixel outside the image")]
    fn set_outside_panics() {
        Image::new(2, 2, 1).unwrap().set(0, 0, 2, 1.0);
    }

    #[test]
    #[should_panic(expected = "pixel outside the image")]
    fn set_right_panics() {
        Image::new(2, 2, 1).unwrap().set(0, 2, 0, 1.0);
    }

    #[test]
    fn regions_clamp_to_the_edge() {
        let image = ramp(3, 2, 1);
        // 0 1 2
        // 3 4 5
        let region = image.region(Rect::new(-1, -1, 5, 4));
        assert_eq!(
            region.plane(0),
            &[
                0.0, 0.0, 1.0, 2.0, 2.0, //
                0.0, 0.0, 1.0, 2.0, 2.0, //
                3.0, 3.0, 4.0, 5.0, 5.0, //
                3.0, 3.0, 4.0, 5.0, 5.0,
            ]
        );
        assert_eq!(image.region(Rect::new(1, 1, 1, 1)).plane(0), &[4.0]);
    }

    #[test]
    #[should_panic(expected = "empty region")]
    fn empty_region_panics() {
        let _ = ramp(2, 2, 1).region(Rect::new(0, 0, 0, 1));
    }

    #[test]
    #[should_panic(expected = "empty region")]
    fn empty_region_height_panics() {
        let _ = ramp(2, 2, 1).region(Rect::new(0, 0, 1, 0));
    }

    #[test]
    fn pastes_rectangles() {
        let source = ramp(3, 3, 2);
        let mut target = Image::new(4, 4, 2).unwrap();
        target.paste(&source, Rect::new(1, 1, 2, 2), 2, 0);
        assert_eq!(target.get(0, 2, 0), source.get(0, 1, 1));
        assert_eq!(target.get(1, 3, 1), source.get(1, 2, 2));
        assert_eq!(target.get(0, 0, 0), 0.0);
    }

    #[test]
    #[should_panic(expected = "channel counts differ")]
    fn paste_needs_the_same_channels() {
        Image::new(2, 2, 1)
            .unwrap()
            .paste(&ramp(2, 2, 3), Rect::new(0, 0, 1, 1), 0, 0);
    }

    #[test]
    #[should_panic(expected = "source rectangle starts left of the image")]
    fn paste_rejects_negative_x() {
        Image::new(2, 2, 1)
            .unwrap()
            .paste(&ramp(2, 2, 1), Rect::new(-1, 0, 1, 1), 0, 0);
    }

    #[test]
    #[should_panic(expected = "source rectangle starts above the image")]
    fn paste_rejects_negative_y() {
        Image::new(2, 2, 1)
            .unwrap()
            .paste(&ramp(2, 2, 1), Rect::new(0, -1, 1, 1), 0, 0);
    }

    #[test]
    #[should_panic(expected = "source rectangle leaves the source image")]
    fn paste_rejects_large_sources() {
        Image::new(4, 4, 1)
            .unwrap()
            .paste(&ramp(2, 2, 1), Rect::new(1, 0, 2, 1), 0, 0);
    }

    #[test]
    #[should_panic(expected = "source rectangle leaves the source image")]
    fn paste_rejects_tall_sources() {
        Image::new(4, 4, 1)
            .unwrap()
            .paste(&ramp(2, 2, 1), Rect::new(0, 1, 1, 2), 0, 0);
    }

    #[test]
    #[should_panic(expected = "target rectangle leaves the image")]
    fn paste_rejects_wide_targets() {
        Image::new(2, 2, 1)
            .unwrap()
            .paste(&ramp(2, 2, 1), Rect::new(0, 0, 2, 1), 1, 0);
    }

    #[test]
    #[should_panic(expected = "target rectangle leaves the image")]
    fn paste_rejects_tall_targets() {
        Image::new(2, 2, 1)
            .unwrap()
            .paste(&ramp(2, 2, 1), Rect::new(0, 0, 1, 2), 0, 1);
    }
}
