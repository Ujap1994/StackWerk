//! The Weighted method: every frame contributes to every pixel with a smooth
//! weight that grows steeply with its focus. Where no frame carries detail
//! (flat areas), the frames are averaged, which also lowers the noise.

use stackwerk_align::Plane;
use stackwerk_core::Image;

use crate::filters::gaussian_blur;
use crate::focus::{FocusOptions, focus_map};

/// Options of the Weighted method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeightedOptions {
    /// How focus is measured.
    pub focus: FocusOptions,
    /// Standard deviation of the weight smoothing in pixels.
    pub smoothing: f32,
    /// Exponent of the focus: higher values approach picking the sharpest frame.
    pub power: f32,
}

impl Default for WeightedOptions {
    fn default() -> Self {
        Self {
            focus: FocusOptions::default(),
            smoothing: 2.0,
            power: 4.0,
        }
    }
}

/// A typical focus value of a sharp edge in linear light.
const FOCUS_SCALE: f32 = 1e-3;

/// A frame's weights: smoothed focus to the power, zero where it has no data.
pub(crate) fn weights(
    frame: &Image,
    valid: Option<&[bool]>,
    focus: &FocusOptions,
    smoothing: f32,
    power: f32,
) -> Vec<f32> {
    let (w, h) = (frame.width(), frame.height());
    let smoothed = gaussian_blur(&focus_map(&Plane::luminance(frame), focus), w, h, smoothing);
    smoothed
        .iter()
        .enumerate()
        .map(|(i, &f)| {
            if valid.is_some_and(|v| !v[i]) {
                0.0
            } else {
                // The same scale for every frame keeps them comparable and the
                // powers within f32; a tiny floor makes areas without detail
                // an average of all frames.
                (f / FOCUS_SCALE).powf(power) + 1e-30
            }
        })
        .collect()
}

/// Weighted fusion of frames added one after the other.
#[derive(Debug, Clone)]
pub struct WeightedFusion {
    options: WeightedOptions,
    width: usize,
    height: usize,
    sums: Vec<Vec<f32>>,
    total: Vec<f32>,
}

impl WeightedFusion {
    /// An empty fusion for frames of this size.
    #[must_use]
    pub fn new(width: usize, height: usize, channels: usize, options: WeightedOptions) -> Self {
        Self {
            options,
            width,
            height,
            sums: vec![vec![0.0; width * height]; channels],
            total: vec![0.0; width * height],
        }
    }

    /// Adds an aligned frame; `valid` marks the pixels it covers.
    ///
    /// # Panics
    ///
    /// If the frame differs in size or channels.
    pub fn add(&mut self, frame: &Image, valid: Option<&[bool]>) {
        assert_eq!(
            (frame.width(), frame.height(), frame.channels()),
            (self.width, self.height, self.sums.len()),
            "frame size"
        );
        let weights = weights(
            frame,
            valid,
            &self.options.focus,
            self.options.smoothing,
            self.options.power,
        );
        for (c, sum) in self.sums.iter_mut().enumerate() {
            for ((s, &v), &w) in sum.iter_mut().zip(frame.plane(c)).zip(&weights) {
                *s += w * v;
            }
        }
        for (t, w) in self.total.iter_mut().zip(&weights) {
            *t += w;
        }
    }

    /// The fused image (black where no frame had data).
    ///
    /// # Panics
    ///
    /// Never: the planes have the frame size.
    #[must_use]
    pub fn finish(self) -> Image {
        let total = self.total;
        let planes = self
            .sums
            .into_iter()
            .map(|sum| {
                sum.iter()
                    .zip(&total)
                    .map(|(s, &t)| if t > 0.0 { s / t } else { 0.0 })
                    .collect()
            })
            .collect();
        Image::from_planes(self.width, self.height, planes).expect("planes of the frame size")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(sharp_left: bool) -> Image {
        let plane: Vec<f32> = (0..32 * 16)
            .map(|i| {
                let x = i % 32;
                let detail = if (x < 16) == sharp_left {
                    ((x + i / 32) % 2) as f32 * 0.4
                } else {
                    0.2
                };
                0.3 + detail
            })
            .collect();
        Image::from_planes(32, 16, vec![plane]).unwrap()
    }

    /// Without noise handling: half of these tiny frames is a pixel checker,
    /// which a noise estimate cannot tell from noise.
    fn plain() -> WeightedOptions {
        let focus = FocusOptions {
            noise_aware: false,
            ..FocusOptions::default()
        };
        WeightedOptions {
            focus,
            ..WeightedOptions::default()
        }
    }

    #[test]
    fn takes_each_region_from_its_sharp_frame() {
        let mut fusion = WeightedFusion::new(32, 16, 1, plain());
        fusion.add(&frame(true), None);
        fusion.add(&frame(false), None);
        let result = fusion.finish();
        // Checker values (0.3 / 0.7) survive on both sides.
        for x in [4, 27] {
            let value = result.get(0, x, 8);
            assert!(!(0.35..=0.65).contains(&value), "x {x}: {value}");
        }
    }

    #[test]
    fn invalid_pixels_do_not_count() {
        let mut fusion = WeightedFusion::new(32, 16, 1, plain());
        let mut valid = vec![true; 32 * 16];
        valid[0] = false;
        fusion.add(&frame(true), Some(&valid));
        fusion.add(&frame(false), Some(&vec![false; 32 * 16]));
        let result = fusion.finish();
        assert_eq!(result.get(0, 0, 0), 0.0);
        assert!((result.get(0, 1, 0) - frame(true).get(0, 1, 0)).abs() < 1e-6);
    }

    #[test]
    #[should_panic(expected = "frame size")]
    fn frames_must_match() {
        let mut fusion = WeightedFusion::new(4, 4, 1, WeightedOptions::default());
        fusion.add(&frame(true), None);
    }
}
