//! Exposure normalization (flicker): a robust gain and offset per channel
//! between a frame and the reference. The fit compares block means of
//! strongly reduced images, which defocus leaves unchanged, by iteratively
//! reweighted least squares with Tukey's biweight (P. W. Holland,
//! R. E. Welsch, "Robust regression using iteratively reweighted
//! least-squares", Communications in Statistics 6(9), 1977).
//!
//! Flicker in linear data is a pure gain, and defocus lowers contrast, which
//! a straight line with offset would mistake for a lower gain. So the gain
//! alone is fitted first; an offset is added only when it explains the data
//! clearly better over a wide range of brightness.

use crate::plane::Plane;
use crate::transform::Transform;

/// The longer side of the reduced images the fit uses.
pub const EXPOSURE_SIZE: usize = 32;
/// Values at or above this are treated as clipped.
const CLIPPED: f64 = 0.95;
/// Tukey's tuning constant (95 % efficiency for Gaussian residuals).
const TUKEY: f64 = 4.685;

/// A linear exposure difference: `frame = gain · reference + offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exposure {
    /// Multiplicative difference.
    pub gain: f64,
    /// Additive difference.
    pub offset: f64,
}

impl Default for Exposure {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

impl Exposure {
    /// No difference.
    pub const NEUTRAL: Self = Self {
        gain: 1.0,
        offset: 0.0,
    };

    /// A frame value brought to the reference's exposure.
    #[must_use]
    pub fn correct(&self, value: f32) -> f32 {
        ((f64::from(value) - self.offset) / self.gain) as f32
    }
}

/// Block means of one channel, and which blocks contain clipped pixels.
/// Clipped highlights lose light when sharp but not when blurred, so such
/// blocks would fake an exposure change.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockMeans {
    /// Mean per block (see [`Plane::shrink`]).
    pub means: Plane,
    /// Fraction of clipped pixels per block.
    pub clipped: Plane,
}

impl BlockMeans {
    /// Reduces a channel by `factor`.
    #[must_use]
    pub fn new(plane: &Plane, factor: usize) -> Self {
        Self {
            means: plane.shrink(factor),
            clipped: plane.shrink_with(factor, |v| f32::from(u8::from(f64::from(v) >= CLIPPED))),
        }
    }
}

/// Median of a slice (reordered in place); 0 for an empty slice.
pub(crate) fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let middle = values.len() / 2;
    *values.select_nth_unstable_by(middle, f64::total_cmp).1
}

/// Robust fit of `y = gain · x + offset` (`with_offset`) or `y = gain · x`.
/// Returns the fit and the robust scale of its residuals.
fn robust_fit(pairs: &[(f64, f64)], with_offset: bool) -> Option<(Exposure, f64)> {
    let mut weights = vec![1.0; pairs.len()];
    let mut fit = Exposure::NEUTRAL;
    let mut scale = 0.0;
    for _ in 0..12 {
        let (mut sw, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (&(x, y), &w) in pairs.iter().zip(&weights) {
            sw += w;
            sx += w * x;
            sy += w * y;
            sxx += w * x * x;
            sxy += w * x * y;
        }
        // At least half the points keep a weight, so `sw` stays positive.
        if sxx <= 0.0 {
            return None;
        }
        let (mx, my) = (sx / sw, sy / sw);
        let variance = sxx / sw - mx * mx;
        fit = if with_offset {
            if variance <= 1e-9 {
                return None;
            }
            let gain = (sxy / sw - mx * my) / variance;
            Exposure {
                gain,
                offset: my - gain * mx,
            }
        } else {
            Exposure {
                gain: sxy / sxx,
                offset: 0.0,
            }
        };
        let mut residuals: Vec<f64> = pairs
            .iter()
            .map(|&(x, y)| (y - fit.gain * x - fit.offset).abs())
            .collect();
        scale = 1.4826 * median(&mut residuals.clone());
        if scale <= 1e-12 {
            break;
        }
        let limit = TUKEY * scale;
        for (w, r) in weights.iter_mut().zip(residuals.iter_mut()) {
            let u = *r / limit;
            *w = if u < 1.0 { (1.0 - u * u).powi(2) } else { 0.0 };
        }
    }
    (fit.gain > 0.0).then_some((fit, scale))
}

/// The exposure difference behind value pairs `(reference, frame)`.
pub(crate) fn robust_line(pairs: &[(f64, f64)]) -> Exposure {
    if pairs.len() < 16 {
        return Exposure::NEUTRAL;
    }
    let Some((gain, gain_scale)) = robust_fit(pairs, false) else {
        return Exposure::NEUTRAL;
    };
    // An offset is only identifiable when the data reach from near black to
    // bright; otherwise lost contrast would pose as one.
    let (low, high) = pairs
        .iter()
        .fold((f64::INFINITY, 0.0f64), |(l, h), &(x, _)| {
            (l.min(x), h.max(x))
        });
    let wide = low < 0.25 * high;
    match robust_fit(pairs, true) {
        Some((line, line_scale)) if wide && line_scale < 0.5 * gain_scale => line,
        _ => gain,
    }
}

/// Fits the exposure of `frame` against `reference`, both reduced by
/// `factor` with [`BlockMeans::new`]; `transform` maps full-resolution
/// reference pixels to frame pixels. Blocks with clipped pixels are left out.
#[must_use]
pub fn fit_exposure(
    reference: &BlockMeans,
    frame: &BlockMeans,
    transform: &Transform,
    factor: usize,
) -> Exposure {
    let f = factor as f64;
    let enlarge = Transform([
        [f, 0.0, (f - 1.0) / 2.0],
        [0.0, f, (f - 1.0) / 2.0],
        [0.0, 0.0, 1.0],
    ]);
    let back = (1.0 - f) / (2.0 * f);
    let reduce = Transform([[1.0 / f, 0.0, back], [0.0, 1.0 / f, back], [0.0, 0.0, 1.0]]);
    let small = reduce.then(transform).then(&enlarge);
    let (w, h) = (reference.means.width, reference.means.height);
    let (max_x, max_y) = (
        frame.means.width as f64 - 1.0,
        frame.means.height as f64 - 1.0,
    );
    let mut pairs = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = small.apply((x as f64, y as f64));
            if !(fx >= 0.0 && fy >= 0.0 && fx <= max_x && fy <= max_y) {
                continue;
            }
            let clean =
                reference.clipped.data[y * w + x] == 0.0 && frame.clipped.sample(fx, fy) == 0.0;
            if clean {
                pairs.push((
                    f64::from(reference.means.data[y * w + x]),
                    f64::from(frame.means.sample(fx, fy)),
                ));
            }
        }
    }
    robust_line(&pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn means(plane: &Plane) -> BlockMeans {
        BlockMeans::new(plane, 1)
    }

    fn ramp(gain: f32, offset: f32) -> Plane {
        Plane::new(
            20,
            20,
            (0..400)
                .map(|i| ((i % 20) as f32 / 40.0 + (i / 20) as f32 / 80.0) * gain + offset)
                .collect(),
        )
    }

    #[test]
    fn recovers_gain_and_offset() {
        let exposure = fit_exposure(
            &means(&ramp(1.0, 0.0)),
            &means(&ramp(1.1, 0.02)),
            &Transform::IDENTITY,
            1,
        );
        assert!((exposure.gain - 1.1).abs() < 1e-6, "{exposure:?}");
        assert!((exposure.offset - 0.02).abs() < 1e-6, "{exposure:?}");
        assert!((exposure.correct(1.12) - 1.0).abs() < 1e-6);
        assert_eq!(Exposure::default(), Exposure::NEUTRAL);
    }

    #[test]
    fn ignores_outliers_and_clipping() {
        let reference = ramp(1.0, 0.0);
        let mut frame = ramp(0.9, 0.0);
        for i in (0..400).step_by(9) {
            frame.data[i] += 0.3;
        }
        frame.data[399] = 1.0;
        let mut reference = reference;
        reference.data[398] = 1.0;
        let exposure = fit_exposure(&means(&reference), &means(&frame), &Transform::IDENTITY, 1);
        assert!((exposure.gain - 0.9).abs() < 1e-3, "{exposure:?}");
        assert!(exposure.offset.abs() < 1e-3, "{exposure:?}");
    }

    #[test]
    fn maps_reduced_coordinates() {
        // Shrinking by 2 puts the block centers half a pixel in.
        let full = Plane::new(
            40,
            40,
            (0..1600).map(|i| (i % 40) as f32 / 80.0 + 0.1).collect(),
        );
        let shifted = Plane::new(
            40,
            40,
            (0..1600)
                .map(|i| ((i % 40) as f32 + 2.0) / 80.0 * 1.2 + 0.12)
                .collect(),
        );
        let exposure = fit_exposure(
            &BlockMeans::new(&full, 2),
            &BlockMeans::new(&shifted, 2),
            &Transform::translation(-2.0, 0.0),
            2,
        );
        assert!((exposure.gain - 1.2).abs() < 1e-3, "{exposure:?}");
    }

    #[test]
    fn contrast_loss_is_not_mistaken_for_exposure() {
        // A blurred frame: same means, less contrast around them.
        let pairs: Vec<(f64, f64)> = (0..100)
            .map(|i| {
                let x = 0.2 + 0.002 * f64::from(i);
                (x, 0.3 + 0.5 * (x - 0.3))
            })
            .collect();
        let exposure = robust_line(&pairs);
        assert_eq!(exposure.offset, 0.0);
        assert!((exposure.gain - 1.0).abs() < 0.05, "{exposure:?}");
    }

    #[test]
    fn degenerate_inputs_stay_neutral() {
        assert_eq!(robust_line(&[(0.5, 0.5); 4]), Exposure::NEUTRAL);
        let flat = robust_line(&[(0.5, 0.6); 40]);
        assert!((flat.gain - 1.2).abs() < 1e-9);
        assert_eq!(flat.offset, 0.0);
        assert_eq!(robust_line(&[(0.0, 0.6); 40]), Exposure::NEUTRAL);
        assert_eq!(robust_line(&[(0.5, -0.5); 40]), Exposure::NEUTRAL);
        assert_eq!(robust_fit(&[(0.5, 0.6); 40], true), None);
        let mut values = Vec::new();
        assert_eq!(median(&mut values), 0.0);
        // No overlap.
        let far = Transform::translation(1e4, 0.0);
        assert_eq!(
            fit_exposure(&means(&ramp(1.0, 0.0)), &means(&ramp(2.0, 0.0)), &far, 1),
            Exposure::NEUTRAL
        );
    }
}
