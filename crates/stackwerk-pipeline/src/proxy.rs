//! Proxies: small copies of the aligned frames, kept after a stack, from
//! which another fusion setting is previewed in about a second while the
//! full resolution is computed again.

// Sizes move between integer and float types; they are far below the
// limits where this loses precision.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use half::f16;
use rayon::prelude::*;
use stackwerk_align::Warped;
use stackwerk_core::{Image, Rect};
use stackwerk_fuse::{DepthMapFusion, Method, PyramidFusion, Settings, WeightedFusion};

/// Proxy pixels of all frames together: about a second of fusion.
const TOTAL_PIXELS: usize = 50_000_000;

/// The memory proxies keep at most, in bytes.
pub const MAX_BYTES: u64 = (TOTAL_PIXELS * BYTES_PER_PIXEL) as u64;

/// Proxy pixels per frame at most (and at least, when there are many frames).
const FRAME_PIXELS: (usize, usize) = (200_000, 1_000_000);

/// Bytes a proxy keeps per pixel: three half floats and the coverage.
const BYTES_PER_PIXEL: usize = 7;

/// One frame of a proxy.
#[derive(Debug, Clone, PartialEq)]
struct ProxyFrame {
    planes: Vec<Vec<f16>>,
    valid: Vec<bool>,
}

/// Small copies of the aligned frames of a stack, in focus order.
#[derive(Debug, Clone, PartialEq)]
pub struct Proxies {
    width: usize,
    height: usize,
    /// Full-size pixels per proxy pixel along each axis.
    factor: usize,
    frames: Vec<Option<ProxyFrame>>,
    /// The area every frame covers, in proxy pixels.
    crop: Option<Rect>,
}

/// The reduction factor for proxies of `count` frames of `width × height`.
#[must_use]
pub fn proxy_factor(width: usize, height: usize, count: usize) -> usize {
    let per_frame = (TOTAL_PIXELS / count.max(1)).clamp(FRAME_PIXELS.0, FRAME_PIXELS.1);
    let ratio = (width * height) as f64 / per_frame as f64;
    (ratio.sqrt().ceil() as usize).max(1)
}

/// Block means of a plane, `factor × factor` pixels each (clipped at the
/// right and bottom edges).
fn shrink(data: &[f32], width: usize, height: usize, factor: usize) -> Vec<f32> {
    let (w, h) = (width.div_ceil(factor), height.div_ceil(factor));
    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(row, line)| {
        let rows = row * factor..((row + 1) * factor).min(height);
        let count_y = rows.len();
        let mut sums = vec![0.0f64; w];
        for y in rows {
            for (sum, block) in sums
                .iter_mut()
                .zip(data[y * width..(y + 1) * width].chunks(factor))
            {
                *sum += block.iter().map(|&v| f64::from(v)).sum::<f64>();
            }
        }
        for (x, (value, sum)) in line.iter_mut().zip(&sums).enumerate() {
            let count_x = (width - x * factor).min(factor);
            *value = (sum / (count_x * count_y) as f64) as f32;
        }
    });
    out
}

/// Scales the pixel sizes of fusion settings to proxies reduced by
/// `factor`, so that a proxy looks like a small copy of the full result.
fn scaled(settings: &Settings, factor: usize) -> Settings {
    let f = factor as f32;
    let mut out = *settings;
    out.depth_map.smoothing /= f;
    out.depth_map.radius = (settings.depth_map.radius as f32 / f).round().max(1.0) as usize;
    out.weighted.smoothing /= f;
    out.pyramid.color.smoothing /= f;
    out
}

impl Proxies {
    /// Empty proxies for `count` frames of `width × height`, reduced by
    /// [`proxy_factor`].
    #[must_use]
    pub fn new(width: usize, height: usize, count: usize) -> Self {
        let factor = proxy_factor(width, height, count);
        Self {
            width: width.div_ceil(factor),
            height: height.div_ceil(factor),
            factor,
            frames: vec![None; count],
            crop: None,
        }
    }

    /// Keeps a reduced copy of the resampled frame at focus position `at`.
    pub fn add(&mut self, at: usize, warped: &Warped) {
        let image = &warped.image;
        let (w, h) = (image.width(), image.height());
        let planes = (0..image.channels())
            .map(|c| {
                shrink(image.plane(c), w, h, self.factor)
                    .into_iter()
                    .map(f16::from_f32)
                    .collect()
            })
            .collect();
        let coverage: Vec<f32> = warped
            .valid
            .iter()
            .map(|&v| f32::from(u8::from(v)))
            .collect();
        let valid = shrink(&coverage, w, h, self.factor)
            .into_iter()
            .map(|v| v >= 0.999)
            .collect();
        self.frames[at] = Some(ProxyFrame { planes, valid });
    }

    /// Sets the area every frame covers (in full-size pixels).
    pub fn set_crop(&mut self, crop: Option<Rect>) {
        let f = self.factor;
        self.crop = crop.map(|rect| Rect {
            x: rect.x.div_euclid(f.cast_signed()),
            y: rect.y.div_euclid(f.cast_signed()),
            width: (rect.width / f).max(1),
            height: (rect.height / f).max(1),
        });
    }

    /// Size of a proxy frame.
    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Full-size pixels per proxy pixel along each axis.
    #[must_use]
    pub fn factor(&self) -> usize {
        self.factor
    }

    /// The proxy frames as images with their valid pixels.
    fn images(&self) -> Vec<(Image, &[bool])> {
        let (w, h) = (self.width, self.height);
        self.frames
            .iter()
            .map(|frame| {
                let frame = frame.as_ref().expect("every frame was added");
                let planes = frame
                    .planes
                    .iter()
                    .map(|plane| plane.iter().map(|v| v.to_f32()).collect())
                    .collect();
                let image = Image::from_planes(w, h, planes).expect("planes of the proxy size");
                (image, frame.valid.as_slice())
            })
            .collect()
    }

    /// The first pass of the Depth Map method over `frames`, planned.
    fn depth_fusion(&self, frames: &[(Image, &[bool])], settings: &Settings) -> DepthMapFusion {
        let channels = frames[0].0.channels();
        let mut fusion = DepthMapFusion::new(self.width, self.height, channels, settings.depth_map);
        for (k, (image, valid)) in frames.iter().enumerate() {
            fusion.observe(k, image, Some(valid));
        }
        fusion.plan();
        fusion
    }

    /// `image` cropped like the full result when `crop`.
    fn cut(&self, image: Image, crop: bool) -> Image {
        match self.crop.filter(|_| crop) {
            Some(rect) => image.region(rect),
            None => image,
        }
    }

    /// Fuses the proxies with `settings` (pixel sizes scaled to the
    /// proxies): the reduced result, cropped like the full one when `crop`,
    /// and the depth map when the method makes one or `depth_map` asks.
    ///
    /// # Panics
    ///
    /// If a frame was never added (a stack has at least one).
    #[must_use]
    pub fn fuse(&self, settings: &Settings, depth_map: bool, crop: bool) -> (Image, Option<Image>) {
        let (w, h) = (self.width, self.height);
        let settings = scaled(settings, self.factor);
        let frames = self.images();
        let channels = frames[0].0.channels();
        let (image, depth) = match settings.method {
            Method::DepthMap => {
                let mut fusion = self.depth_fusion(&frames, &settings);
                let depth = fusion.depth_image();
                for (k, (image, valid)) in frames.iter().enumerate() {
                    fusion.compose(k, image, Some(valid));
                }
                (fusion.finish(), Some(depth))
            }
            Method::Pyramid => {
                let mut fusion = PyramidFusion::new(w, h, channels, settings.pyramid);
                for (image, valid) in &frames {
                    fusion.add(image, Some(valid));
                }
                (fusion.finish(), None)
            }
            Method::Weighted => {
                let mut fusion = WeightedFusion::new(w, h, channels, settings.weighted);
                for (image, valid) in &frames {
                    fusion.add(image, Some(valid));
                }
                (fusion.finish(), None)
            }
        };
        let depth = depth
            .or_else(|| depth_map.then(|| self.depth_fusion(&frames, &settings).depth_image()));
        (self.cut(image, crop), depth.map(|d| self.cut(d, crop)))
    }

    /// The depth map of the proxies with `settings` (0 = first frame,
    /// 1 = last frame), cropped like the full result when `crop`: where
    /// each frame is in best focus, which is where the Depth Map method
    /// takes its pixels from and where the other methods weigh it most.
    ///
    /// # Panics
    ///
    /// If a frame was never added (a stack has at least one).
    #[must_use]
    pub fn depth(&self, settings: &Settings, crop: bool) -> Image {
        let settings = scaled(settings, self.factor);
        let depth = self.depth_fusion(&self.images(), &settings).depth_image();
        self.cut(depth, crop)
    }

    /// The number of frames.
    #[must_use]
    pub fn count(&self) -> usize {
        self.frames.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factors_keep_about_a_second_of_work() {
        // 33 MP frames: about a megapixel each for a few frames, less for many.
        assert_eq!(proxy_factor(7008, 4672, 10), 6);
        assert_eq!(proxy_factor(7008, 4672, 60), 7);
        assert_eq!(proxy_factor(7008, 4672, 1000), 13);
        assert_eq!(proxy_factor(320, 240, 5), 1);
        const { assert!(MAX_BYTES < 400_000_000) };
    }

    #[test]
    fn shrinks_blocks_and_scales_settings() {
        let data: Vec<f32> = (0..5 * 3).map(|i| i as f32).collect();
        // Blocks of 2 × 2, clipped at the right and the bottom.
        assert_eq!(
            shrink(&data, 5, 3, 2),
            vec![3.0, 5.0, 6.5, 10.5, 12.5, 14.0]
        );
        let settings = Settings::default();
        let small = scaled(&settings, 4);
        assert!((small.depth_map.smoothing - settings.depth_map.smoothing / 4.0).abs() < 1e-6);
        assert_eq!(small.depth_map.radius, 1);
        assert!(small.weighted.smoothing < settings.weighted.smoothing);
        assert_eq!(scaled(&settings, 1), settings);
    }
}
