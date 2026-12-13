//! The Pyramid method: Laplacian pyramid fusion (P. J. Burt, E. H. Adelson,
//! "The Laplacian pyramid as a compact image code", IEEE Trans.
//! Communications 31(4), 1983). At every level and position the coefficient
//! with the highest local energy wins (salience after P. J. Burt,
//! R. J. Kolczynski, "Enhanced image capture through fusion", ICCV 1993),
//! which keeps fine overlapping structures such as hairs.
//!
//! The luminance is fused as its square root, which evens out shot noise
//! and is closer to perception. Where only noise competes, the coefficients
//! are averaged instead of picked, so the result does not collect the noise
//! of blurred frames. The fused luminance stays within the range the frames
//! show at each pixel (no halos beyond the input), and color comes as a
//! focus-weighted average of each frame's color ratios, so hues do not shift.

use stackwerk_align::Plane;
use stackwerk_core::Image;

use crate::filters::box_blur;
use crate::focus::{noise_level, unit_noise};
use crate::weighted::{WeightedOptions, weights};

/// Small offset in the color ratios, so black pixels stay defined.
const RATIO_EPSILON: f32 = 1e-4;

/// Options of the Pyramid method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PyramidOptions {
    /// Radius of the local-energy window that decides between coefficients.
    pub salience_radius: usize,
    /// Keep the fused luminance within the range of the frames.
    pub contrast_limit: bool,
    /// Weights for the color.
    pub color: WeightedOptions,
}

impl Default for PyramidOptions {
    fn default() -> Self {
        Self {
            salience_radius: 2,
            contrast_limit: true,
            color: WeightedOptions::default(),
        }
    }
}

/// One-dimensional expansion by 2 with the [1 4 6 4 1]/8 kernel.
fn expand_rows(data: &[f32], width: usize, height: usize, target: usize) -> Vec<f32> {
    const KERNEL: [f32; 5] = [1.0 / 8.0, 4.0 / 8.0, 6.0 / 8.0, 4.0 / 8.0, 1.0 / 8.0];
    let mut out = vec![0.0f32; target * height];
    for (row, line) in out.chunks_exact_mut(target).zip(data.chunks_exact(width)) {
        for (x, value) in row.iter_mut().enumerate() {
            // out[x] = Σ_m K[x − 2m + 2] · coarse[m] over the taps that hit.
            *value = (0..5)
                .filter(|k| (x + k) % 2 == 0)
                .map(|k| {
                    let m = usize::midpoint(x, k).saturating_sub(1).min(width - 1);
                    KERNEL[4 - k] * line[m]
                })
                .sum();
        }
    }
    out
}

fn transpose(data: &[f32], width: usize, height: usize) -> Vec<f32> {
    (0..width * height)
        .map(|i| data[(i % height) * width + i / height])
        .collect()
}

/// Expands a coarse level to `width × height`.
fn expand(coarse: &Plane, width: usize, height: usize) -> Plane {
    let rows = expand_rows(&coarse.data, coarse.width, coarse.height, width);
    let columns = expand_rows(
        &transpose(&rows, width, coarse.height),
        coarse.height,
        width,
        height,
    );
    Plane::new(width, height, transpose(&columns, height, width))
}

/// Laplacian levels (finest first) and the low-pass residual.
fn laplacian(plane: &Plane, levels: usize) -> (Vec<Plane>, Plane) {
    let mut out = Vec::with_capacity(levels);
    let mut current = plane.clone();
    for _ in 0..levels {
        let coarse = current.downsample();
        let up = expand(&coarse, current.width, current.height);
        let detail = current
            .data
            .iter()
            .zip(&up.data)
            .map(|(a, b)| a - b)
            .collect();
        out.push(Plane::new(current.width, current.height, detail));
        current = coarse;
    }
    (out, current)
}

/// Local energy of a level.
fn salience(level: &Plane, radius: usize) -> Vec<f32> {
    let squares: Vec<f32> = level.data.iter().map(|v| v * v).collect();
    box_blur(&squares, level.width, level.height, radius)
}

/// Number of levels for an image (down to about 8 pixels on the short side).
fn level_count(width: usize, height: usize) -> usize {
    let short = width.min(height).max(1);
    ((short as f64 / 8.0).log2().floor().max(1.0) as usize).min(10)
}

/// Pyramid fusion of frames added one after the other.
#[derive(Debug, Clone)]
pub struct PyramidFusion {
    options: PyramidOptions,
    width: usize,
    height: usize,
    channels: usize,
    levels: usize,
    best: Vec<Plane>,
    best_salience: Vec<Vec<f32>>,
    sums: Vec<Vec<f32>>,
    counts: Vec<Vec<f32>>,
    residual: Vec<f32>,
    residual_count: Vec<f32>,
    low: Vec<f32>,
    high: Vec<f32>,
    ratios: Vec<Vec<f32>>,
    total: Vec<f32>,
    thresholds: Vec<f32>,
}

impl PyramidFusion {
    /// An empty fusion for frames of this size.
    #[must_use]
    pub fn new(width: usize, height: usize, channels: usize, options: PyramidOptions) -> Self {
        let levels = level_count(width, height);
        let (mut sizes, mut w, mut h) = (Vec::new(), width, height);
        for _ in 0..levels {
            sizes.push((w, h));
            (w, h) = (w.div_ceil(2), h.div_ceil(2));
        }
        let n = width * height;
        Self {
            options,
            width,
            height,
            channels,
            levels,
            best: sizes
                .iter()
                .map(|&(w, h)| Plane::new(w, h, vec![0.0; w * h]))
                .collect(),
            best_salience: sizes.iter().map(|&(w, h)| vec![-1.0; w * h]).collect(),
            sums: sizes.iter().map(|&(w, h)| vec![0.0; w * h]).collect(),
            counts: sizes.iter().map(|&(w, h)| vec![0.0; w * h]).collect(),
            residual: vec![0.0; w * h],
            residual_count: vec![0.0; w * h],
            low: vec![f32::INFINITY; n],
            high: vec![f32::NEG_INFINITY; n],
            ratios: vec![vec![0.0; n]; channels],
            total: vec![0.0; n],
            thresholds: Vec::new(),
        }
    }

    /// Salience below which a level holds only noise of standard deviation `sigma`.
    fn noise_thresholds(&self, sigma: f32) -> Vec<f32> {
        const SIZE: usize = 256;
        let noise = Plane::new(
            SIZE,
            SIZE,
            unit_noise(SIZE).iter().map(|v| v * sigma).collect(),
        );
        let (levels, _) = laplacian(&noise, self.levels.min(level_count(SIZE, SIZE)));
        let mut thresholds: Vec<f32> = levels
            .iter()
            .map(|level| {
                let mut s = salience(level, self.options.salience_radius);
                let middle = s.len() / 2;
                2.0 * *s.select_nth_unstable_by(middle, f32::total_cmp).1
            })
            .collect();
        // Levels coarser than the noise sample: noise has averaged out.
        thresholds.resize(self.levels, 0.0);
        thresholds
    }

    /// Adds an aligned frame; `valid` marks the pixels it covers.
    ///
    /// # Panics
    ///
    /// If the frame differs in size or channels.
    pub fn add(&mut self, frame: &Image, valid: Option<&[bool]>) {
        assert_eq!(
            (frame.width(), frame.height(), frame.channels()),
            (self.width, self.height, self.channels),
            "frame size"
        );
        let luminance = Plane::luminance(frame);
        let root = Plane::new(
            self.width,
            self.height,
            luminance.data.iter().map(|v| v.max(0.0).sqrt()).collect(),
        );
        if self.thresholds.is_empty() {
            self.thresholds =
                self.noise_thresholds(noise_level(&root.data, self.width, self.height));
        }
        let mut mask = Plane::new(
            self.width,
            self.height,
            (0..self.width * self.height)
                .map(|i| f32::from(u8::from(valid.is_none_or(|v| v[i]))))
                .collect(),
        );
        let (levels, top) = laplacian(&root, self.levels);
        for (l, level) in levels.iter().enumerate() {
            let energy = salience(level, self.options.salience_radius);
            for i in 0..level.data.len() {
                // A coarse coefficient needs data under all of its support.
                if mask.data[i] < 0.999 {
                    continue;
                }
                if energy[i] > self.best_salience[l][i] {
                    self.best_salience[l][i] = energy[i];
                    self.best[l].data[i] = level.data[i];
                }
                self.sums[l][i] += level.data[i];
                self.counts[l][i] += 1.0;
            }
            mask = mask.downsample();
        }
        for i in 0..top.data.len() {
            if mask.data[i] >= 0.999 {
                self.residual[i] += top.data[i];
                self.residual_count[i] += 1.0;
            }
        }
        let weights = weights(
            frame,
            valid,
            &self.options.color.focus,
            self.options.color.smoothing,
            self.options.color.power,
        );
        for i in 0..self.width * self.height {
            if valid.is_some_and(|v| !v[i]) {
                continue;
            }
            self.low[i] = self.low[i].min(root.data[i]);
            self.high[i] = self.high[i].max(root.data[i]);
            let y = luminance.data[i].max(0.0) + RATIO_EPSILON;
            for (c, ratio) in self.ratios.iter_mut().enumerate() {
                ratio[i] += weights[i] * (frame.plane(c)[i].max(0.0) + RATIO_EPSILON) / y;
            }
            self.total[i] += weights[i];
        }
    }

    /// The fused image (black where no frame had data).
    ///
    /// # Panics
    ///
    /// Never: the planes have the frame size.
    #[must_use]
    pub fn finish(self) -> Image {
        // The residual has the size of the level below the coarsest one.
        let (mut w, mut h) = (self.width, self.height);
        for _ in 0..self.levels {
            (w, h) = (w.div_ceil(2), h.div_ceil(2));
        }
        let residual = self
            .residual
            .iter()
            .zip(&self.residual_count)
            .map(|(s, &n)| if n > 0.0 { s / n } else { 0.0 })
            .collect();
        let mut current = Plane::new(w, h, residual);
        for l in (0..self.levels).rev() {
            let best = &self.best[l];
            let mut up = expand(&current, best.width, best.height);
            for i in 0..up.data.len() {
                let coefficient = if self.best_salience[l][i] >= self.thresholds[l] {
                    best.data[i]
                } else if self.counts[l][i] > 0.0 {
                    self.sums[l][i] / self.counts[l][i]
                } else {
                    0.0
                };
                up.data[i] += coefficient;
            }
            current = up;
        }
        let planes = (0..self.channels)
            .map(|c| {
                (0..self.width * self.height)
                    .map(|i| {
                        if self.total[i] <= 0.0 {
                            return 0.0;
                        }
                        let mut root = current.data[i].max(0.0);
                        if self.options.contrast_limit {
                            root = root.clamp(self.low[i], self.high[i]);
                        }
                        let y = root * root + RATIO_EPSILON;
                        (y * self.ratios[c][i] / self.total[i] - RATIO_EPSILON).max(0.0)
                    })
                    .collect()
            })
            .collect();
        Image::from_planes(self.width, self.height, planes).expect("planes of the frame size")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus::FocusOptions;

    fn plain() -> PyramidOptions {
        let focus = FocusOptions {
            noise_aware: false,
            ..FocusOptions::default()
        };
        PyramidOptions {
            color: WeightedOptions {
                focus,
                ..WeightedOptions::default()
            },
            ..PyramidOptions::default()
        }
    }

    #[test]
    fn pyramids_reconstruct_exactly() {
        let plane = Plane::new(
            37,
            21,
            (0..37 * 21)
                .map(|i| ((i * 7919) % 101) as f32 / 101.0)
                .collect(),
        );
        let (levels, top) = laplacian(&plane, 3);
        let mut current = top;
        for level in levels.iter().rev() {
            let mut up = expand(&current, level.width, level.height);
            for (u, l) in up.data.iter_mut().zip(&level.data) {
                *u += l;
            }
            current = up;
        }
        assert!(
            current
                .data
                .iter()
                .zip(&plane.data)
                .all(|(a, b)| (a - b).abs() < 1e-5)
        );
        assert_eq!(level_count(8, 8), 1);
        assert_eq!(level_count(1024, 768), 6);
        assert_eq!(level_count(1 << 20, 1 << 20), 10);
    }

    fn frame(sharp_left: bool, tint: [f32; 3]) -> Image {
        let planes = tint
            .iter()
            .map(|t| {
                (0..64 * 32)
                    .map(|i| {
                        let x = i % 64;
                        let detail = if (x < 32) == sharp_left {
                            (((x / 2) + (i / 64 / 2)) % 2) as f32 * 0.4
                        } else {
                            0.2
                        };
                        t * (0.3 + detail)
                    })
                    .collect()
            })
            .collect();
        Image::from_planes(64, 32, planes).unwrap()
    }

    #[test]
    fn keeps_detail_from_both_frames_and_their_color() {
        let mut fusion = PyramidFusion::new(64, 32, 3, plain());
        let tint = [1.0, 0.8, 0.5];
        fusion.add(&frame(true, tint), None);
        fusion.add(&frame(false, tint), None);
        let result = fusion.finish();
        for x in [8, 52] {
            let (dark, bright) = (
                result.get(1, x, 16).min(result.get(1, x + 2, 16)),
                result.get(1, x, 16).max(result.get(1, x + 2, 16)),
            );
            assert!(bright - dark > 0.25, "x {x}: {dark} {bright}");
            // Color ratios kept.
            assert!((result.get(0, x, 16) / result.get(1, x, 16) - 1.25).abs() < 0.02);
        }
    }

    #[test]
    fn noise_only_levels_are_averaged_and_masks_respected() {
        let mut options = plain();
        options.contrast_limit = false;
        let mut fusion = PyramidFusion::new(64, 32, 3, options);
        fusion.thresholds = vec![f32::INFINITY; fusion.levels];
        let tint = [0.5, 0.5, 0.5];
        let mut valid = vec![true; 64 * 32];
        valid[0] = false;
        fusion.add(&frame(true, tint), Some(&valid));
        fusion.add(&frame(false, tint), Some(&vec![false; 64 * 32]));
        let result = fusion.finish();
        assert_eq!(result.get(0, 0, 0), 0.0);
        // Only one valid frame: averaging reproduces it.
        assert!((result.get(0, 30, 20) - frame(true, tint).get(0, 30, 20)).abs() < 0.02);
    }

    #[test]
    #[should_panic(expected = "frame size")]
    fn frames_must_match() {
        PyramidFusion::new(4, 4, 1, plain()).add(&frame(true, [1.0; 3]), None);
    }
}
