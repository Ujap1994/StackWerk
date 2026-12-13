//! The Depth Map method: for every pixel the frame in best focus is found
//! (with sub-frame precision from a parabola through its neighbors), the
//! resulting depth map is regularized so it follows the subject's edges
//! (confidence-weighted smoothing, hierarchical filling of featureless areas
//! and the guided filter), and every pixel is then interpolated between the
//! two frames around its depth. Continuous surfaces keep their colors and
//! contrast because each pixel comes from at most two neighboring frames.

use stackwerk_align::Plane;
use stackwerk_core::Image;

use crate::filters::gaussian_blur;
use crate::focus::{FocusOptions, focus_map};
use crate::guided::guided_filter;

/// Options of the Depth Map method.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthMapOptions {
    /// How focus is measured.
    pub focus: FocusOptions,
    /// Standard deviation of the confidence-weighted depth smoothing.
    pub smoothing: f32,
    /// Window radius of the edge-preserving filter in pixels.
    pub radius: usize,
    /// How strong an edge of the subject must be to stop the smoothing.
    pub edge: f32,
}

impl Default for DepthMapOptions {
    fn default() -> Self {
        Self {
            focus: FocusOptions::default(),
            smoothing: 1.0,
            radius: 3,
            edge: 1e-3,
        }
    }
}

/// Depth Map fusion: [`observe`](Self::observe) every frame, [`plan`](Self::plan),
/// then [`compose`](Self::compose) every frame again and [`finish`](Self::finish).
#[derive(Debug, Clone)]
pub struct DepthMapFusion {
    options: DepthMapOptions,
    width: usize,
    height: usize,
    channels: usize,
    seen: usize,
    best: Vec<f32>,
    index: Vec<u32>,
    before: Vec<f32>,
    after: Vec<f32>,
    previous: Vec<f32>,
    composite: Vec<f32>,
    depth: Vec<f32>,
    sums: Vec<Vec<f32>>,
    total: Vec<f32>,
}

impl DepthMapFusion {
    /// An empty fusion for frames of this size.
    #[must_use]
    pub fn new(width: usize, height: usize, channels: usize, options: DepthMapOptions) -> Self {
        let n = width * height;
        Self {
            options,
            width,
            height,
            channels,
            seen: 0,
            best: vec![0.0; n],
            index: vec![0; n],
            before: vec![0.0; n],
            after: vec![f32::NAN; n],
            previous: vec![0.0; n],
            composite: vec![0.0; n],
            depth: Vec::new(),
            sums: vec![vec![0.0; n]; channels],
            total: vec![0.0; n],
        }
    }

    fn check(&self, frame: &Image) {
        assert_eq!(
            (frame.width(), frame.height(), frame.channels()),
            (self.width, self.height, self.channels),
            "frame size"
        );
    }

    /// First pass: measures the focus of the next frame (frames come in
    /// focus order); `valid` marks the pixels it covers.
    ///
    /// # Panics
    ///
    /// If the frame differs in size or channels.
    pub fn observe(&mut self, frame: &Image, valid: Option<&[bool]>) {
        self.check(frame);
        let luminance = Plane::luminance(frame);
        let mut focus = focus_map(&luminance, &self.options.focus);
        if let Some(valid) = valid {
            for (f, &ok) in focus.iter_mut().zip(valid) {
                if !ok {
                    *f = 0.0;
                }
            }
        }
        let k = self.seen as u32;
        for i in 0..focus.len() {
            if focus[i] > self.best[i] {
                self.before[i] = if k == 0 { f32::NAN } else { self.previous[i] };
                self.best[i] = focus[i];
                self.index[i] = k;
                self.after[i] = f32::NAN;
                self.composite[i] = luminance.data[i].max(0.0).sqrt();
            } else if k > 0 && self.index[i] == k - 1 && self.best[i] > 0.0 {
                self.after[i] = focus[i];
            }
        }
        if self.seen == 0 {
            self.composite
                .clone_from(&luminance.data.iter().map(|v| v.max(0.0).sqrt()).collect());
        }
        self.previous = focus;
        self.seen += 1;
    }

    /// Sub-frame offset of the peak from a parabola through its neighbors.
    fn offset(before: f32, best: f32, after: f32) -> f32 {
        let curvature = before - 2.0 * best + after;
        if curvature < 0.0 {
            ((before - after) / (2.0 * curvature)).clamp(-0.5, 0.5)
        } else {
            0.0
        }
    }

    /// Computes the regularized depth map from the observed frames.
    ///
    /// # Panics
    ///
    /// If no frame was observed.
    pub fn plan(&mut self) {
        assert!(self.seen > 0, "no frames observed");
        let (w, h) = (self.width, self.height);
        let last = (self.seen - 1) as f32;
        let raw: Vec<f32> = (0..w * h)
            .map(|i| {
                let (before, after) = (self.before[i], self.after[i]);
                let shift = if before.is_nan() || after.is_nan() {
                    0.0
                } else {
                    Self::offset(before, self.best[i], after)
                };
                self.index[i] as f32 + shift
            })
            .collect();
        // Confidence: focus relative to its typical value, in 0..1. Values far
        // below the strongest focus are rounding noise of flat areas.
        let floor = self.best.iter().copied().fold(0.0f32, f32::max) * 1e-6;
        let mut positive: Vec<f32> = self.best.iter().copied().filter(|&b| b > floor).collect();
        let typical = if positive.is_empty() {
            1.0
        } else {
            let middle = positive.len() / 2;
            *positive.select_nth_unstable_by(middle, f32::total_cmp).1
        };
        let confidence: Vec<f32> = self
            .best
            .iter()
            .map(|&b| if b > floor { b / (b + typical) } else { 0.0 })
            .collect();
        // Confidence-weighted smoothing; featureless areas are filled from
        // ever wider surroundings.
        let mut depth = vec![f32::NAN; w * h];
        let mut sigma = self.options.smoothing.max(0.5);
        while depth.iter().any(|d| d.is_nan()) && sigma < (w.max(h) as f32) * 4.0 {
            let weighted: Vec<f32> = raw.iter().zip(&confidence).map(|(d, c)| d * c).collect();
            let numerator = gaussian_blur(&weighted, w, h, sigma);
            let denominator = gaussian_blur(&confidence, w, h, sigma);
            for i in 0..w * h {
                if depth[i].is_nan() && denominator[i] > 1e-3 {
                    depth[i] = numerator[i] / denominator[i];
                }
            }
            sigma *= 8.0;
        }
        for d in &mut depth {
            if d.is_nan() {
                *d = last / 2.0;
            }
        }
        let filtered = guided_filter(
            &self.composite,
            &depth,
            w,
            h,
            self.options.radius,
            self.options.edge,
        );
        self.depth = filtered.iter().map(|d| d.clamp(0.0, last)).collect();
    }

    /// The depth map in frame units (0 = first frame), after [`plan`](Self::plan).
    #[must_use]
    pub fn depth(&self) -> &[f32] {
        &self.depth
    }

    /// The depth map as a gray image (0 = first frame, 1 = last frame).
    ///
    /// # Panics
    ///
    /// Never: the plane has the frame size.
    #[must_use]
    pub fn depth_image(&self) -> Image {
        let last = (self.seen.max(2) - 1) as f32;
        let plane = self.depth.iter().map(|d| d / last).collect();
        Image::from_planes(self.width, self.height, vec![plane]).expect("plane of the frame size")
    }

    /// Second pass: adds frame `index` (in focus order) where the depth map
    /// wants it.
    ///
    /// # Panics
    ///
    /// If the frame differs in size or channels, or [`plan`](Self::plan) was
    /// not called.
    pub fn compose(&mut self, index: usize, frame: &Image, valid: Option<&[bool]>) {
        self.check(frame);
        assert!(!self.depth.is_empty(), "plan() must come first");
        let k = index as f32;
        for i in 0..self.width * self.height {
            if valid.is_some_and(|v| !v[i]) {
                continue;
            }
            let distance = (self.depth[i] - k).abs();
            // Linear interpolation between the frames around the depth; a
            // faint tail lets the nearest covering frame fill borders.
            let weight = (1.0 - distance).max(0.0) + 1e-6 * (-distance).exp();
            for (c, sum) in self.sums.iter_mut().enumerate() {
                sum[i] += weight * frame.plane(c)[i];
            }
            self.total[i] += weight;
        }
    }

    /// The fused image.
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

    /// Frame `k` of three: sharp checker in column band `k`, flat elsewhere.
    fn frame(k: usize) -> Image {
        let plane: Vec<f32> = (0..48 * 16)
            .map(|i| {
                let x = i % 48;
                if x / 16 == k {
                    0.2 + 0.5 * (((x / 2) + (i / 48 / 2)) % 2) as f32
                } else {
                    0.45
                }
            })
            .collect();
        Image::from_planes(48, 16, vec![plane]).unwrap()
    }

    fn plain() -> DepthMapOptions {
        DepthMapOptions {
            focus: FocusOptions {
                noise_aware: false,
                ..FocusOptions::default()
            },
            ..DepthMapOptions::default()
        }
    }

    #[test]
    fn picks_the_sharp_frame_per_region() {
        let mut fusion = DepthMapFusion::new(48, 16, 1, plain());
        for k in 0..3 {
            fusion.observe(&frame(k), None);
        }
        fusion.plan();
        let depth = fusion.depth();
        assert!(depth[8 * 48 + 8] < 0.5, "{}", depth[8 * 48 + 8]);
        assert!(
            (depth[8 * 48 + 24] - 1.0).abs() < 0.5,
            "{}",
            depth[8 * 48 + 24]
        );
        assert!(depth[8 * 48 + 40] > 1.5, "{}", depth[8 * 48 + 40]);
        assert_eq!(fusion.depth_image().width(), 48);
        for k in 0..3 {
            fusion.compose(k, &frame(k), None);
        }
        let result = fusion.finish();
        for x in [6, 24, 41] {
            let v = result.get(0, x, 8);
            assert!(!(0.3..=0.6).contains(&v), "x {x}: {v}");
        }
    }

    #[test]
    fn sub_frame_offsets() {
        assert_eq!(DepthMapFusion::offset(1.0, 2.0, 1.0), 0.0);
        assert!((DepthMapFusion::offset(1.5, 2.0, 1.0) + 1.0 / 6.0).abs() < 1e-6);
        assert_eq!(DepthMapFusion::offset(1.0, 1.0, 1.0), 0.0);
        assert_eq!(DepthMapFusion::offset(2.0, 2.0, 1.0), -0.5);
        assert_eq!(DepthMapFusion::offset(0.0, 1.0, 10.0), 0.0);
    }

    #[test]
    fn featureless_stacks_and_masks() {
        let flat = Image::from_planes(8, 8, vec![vec![0.5; 64]]).unwrap();
        let mut fusion = DepthMapFusion::new(8, 8, 1, plain());
        fusion.observe(&flat, Some(&[false; 64]));
        fusion.observe(&flat, None);
        fusion.observe(&flat, None);
        fusion.plan();
        assert!(fusion.depth().iter().all(|&d| (d - 1.0).abs() < 1e-6));
        fusion.compose(0, &flat, Some(&[false; 64]));
        fusion.compose(2, &flat, None);
        let result = fusion.finish();
        assert!((result.get(0, 3, 3) - 0.5).abs() < 1e-6);
        let empty = DepthMapFusion::new(2, 2, 1, plain());
        assert_eq!(empty.finish().get(0, 0, 0), 0.0);
    }

    #[test]
    fn wide_featureless_areas_are_filled_step_by_step() {
        // Detail only in the first 16 columns of frame 0; the rest is flat.
        let detailed: Vec<f32> = (0..96 * 16)
            .map(|i| {
                if i % 96 < 16 {
                    0.2 + 0.5 * (((i % 96) / 2 + i / 96 / 2) % 2) as f32
                } else {
                    0.45
                }
            })
            .collect();
        let first = Image::from_planes(96, 16, vec![detailed]).unwrap();
        let flat = Image::from_planes(96, 16, vec![vec![0.45; 96 * 16]]).unwrap();
        let mut fusion = DepthMapFusion::new(96, 16, 1, plain());
        fusion.observe(&first, None);
        fusion.observe(&flat, None);
        fusion.plan();
        assert!(
            fusion.depth().iter().all(|&d| d < 0.01),
            "{:?}",
            &fusion.depth()[..8]
        );
    }

    #[test]
    #[should_panic(expected = "no frames observed")]
    fn plan_needs_frames() {
        DepthMapFusion::new(2, 2, 1, plain()).plan();
    }

    #[test]
    #[should_panic(expected = "plan() must come first")]
    fn compose_needs_a_plan() {
        let flat = Image::from_planes(2, 2, vec![vec![0.5; 4]]).unwrap();
        DepthMapFusion::new(2, 2, 1, plain()).compose(0, &flat, None);
    }

    #[test]
    #[should_panic(expected = "frame size")]
    fn frames_must_match() {
        DepthMapFusion::new(2, 2, 1, plain()).observe(&frame(0), None);
    }
}
