//! The Depth Map method: for every pixel the frame in best focus is found
//! (with sub-frame precision from a parabola through its neighbors), the
//! resulting depth map is regularized so it follows the subject's edges
//! (confidence-weighted smoothing, hierarchical filling of featureless areas
//! and the guided filter), and every pixel is then interpolated between the
//! two frames around its depth. Continuous surfaces keep their colors and
//! contrast because each pixel comes from at most two neighboring frames.

use rayon::prelude::*;
use stackwerk_align::Plane;
use stackwerk_core::Image;

use crate::filters::{gaussian_blur, gaussian_blur_owned};
use crate::focus::{FocusOptions, focus_map, select_rank};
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
    /// Number of frames: one more than the highest index observed.
    count: usize,
    best: Vec<f32>,
    index: Vec<u32>,
    before: Vec<f32>,
    after: Vec<f32>,
    /// The focus map of the frame observed last, and of the first one.
    previous: Option<(u32, Vec<f32>)>,
    anchor: Option<(u32, Vec<f32>)>,
    composite: Vec<f32>,
    depth: Vec<f32>,
    sums: Vec<Vec<f32>>,
    total: Vec<f32>,
}

/// Pixels per chunk of the second pass.
const CHUNK: usize = 1 << 12;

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
            count: 0,
            best: vec![0.0; n],
            index: vec![0; n],
            before: vec![0.0; n],
            after: vec![f32::NAN; n],
            previous: None,
            anchor: None,
            composite: vec![0.0; n],
            depth: Vec::new(),
            sums: Vec::new(),
            total: Vec::new(),
        }
    }

    fn check(&self, frame: &Image) {
        assert_eq!(
            (frame.width(), frame.height(), frame.channels()),
            (self.width, self.height, self.channels),
            "frame size"
        );
    }

    /// First pass: measures the focus of frame `index` (its position in
    /// focus order); `valid` marks the pixels it covers. Frames may come in
    /// any order in which each frame's neighbors are observed right before
    /// or after it, or are the first frame observed — for example outwards
    /// from a reference: 5, 4, 3, …, 0, 6, 7, … This lets alignment and
    /// fusion share one pass over the frames.
    ///
    /// # Panics
    ///
    /// If the frame differs in size or channels.
    pub fn observe(&mut self, index: usize, frame: &Image, valid: Option<&[bool]>) {
        self.check(frame);
        let luminance = Plane::luminance(frame);
        let mut focus = focus_map(&luminance, &self.options.focus);
        if let Some(valid) = valid {
            focus.par_iter_mut().zip(valid).for_each(|(f, &ok)| {
                if !ok {
                    *f = 0.0;
                }
            });
        }
        let k = index as u32;
        // The focus maps of the neighbors, where still known.
        let neighbor = |j: i64| -> Option<&[f32]> {
            [&self.previous, &self.anchor]
                .into_iter()
                .flatten()
                .find(|(at, _)| i64::from(*at) == j)
                .map(|(_, map)| map.as_slice())
        };
        let below = neighbor(i64::from(k) - 1);
        let above = neighbor(i64::from(k) + 1);
        let first = self.count == 0;
        (
            &mut self.best,
            &mut self.index,
            &mut self.before,
            &mut self.after,
            &mut self.composite,
            &focus,
            &luminance.data,
        )
            .into_par_iter()
            .enumerate()
            .for_each(|(i, (best, at, before, after, composite, &f, &y))| {
                if f > *best {
                    *before = below.map_or(f32::NAN, |m| m[i]);
                    *after = above.map_or(f32::NAN, |m| m[i]);
                    *best = f;
                    *at = k;
                    *composite = y.max(0.0).sqrt();
                } else if *best > 0.0 {
                    if *at + 1 == k {
                        *after = f;
                    } else if *at == k + 1 {
                        *before = f;
                    }
                }
                // The first frame's luminance guides the smoothing everywhere.
                if first {
                    *composite = y.max(0.0).sqrt();
                }
            });
        if first {
            self.anchor = Some((k, focus.clone()));
        }
        self.previous = Some((k, focus));
        self.count = self.count.max(index + 1);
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
        assert!(self.count > 0, "no frames observed");
        let (w, h) = (self.width, self.height);
        let last = (self.count - 1) as f32;
        // The observations are used up here and freed as soon as possible.
        self.previous = None;
        self.anchor = None;
        let (before, after) = (
            std::mem::take(&mut self.before),
            std::mem::take(&mut self.after),
        );
        let index = std::mem::take(&mut self.index);
        let best = std::mem::take(&mut self.best);
        let raw: Vec<f32> = (&before, &best, &after, &index)
            .into_par_iter()
            .map(|(&before, &best, &after, &index)| {
                let shift = if before.is_nan() || after.is_nan() {
                    0.0
                } else {
                    Self::offset(before, best, after)
                };
                index as f32 + shift
            })
            .collect();
        drop((before, after, index));
        // Confidence: focus relative to its typical value, in 0..1. Values far
        // below the strongest focus are rounding noise of flat areas.
        let floor = best.par_iter().copied().reduce(|| 0.0f32, f32::max) * 1e-6;
        let positive = best.par_iter().filter(|&&b| b > floor).count() as u64;
        let typical = if positive == 0 {
            1.0
        } else {
            let best = &best;
            select_rank(
                h,
                move |y| {
                    best[y * w..(y + 1) * w]
                        .iter()
                        .copied()
                        .filter(move |&b| b > floor)
                },
                positive / 2,
            )
        };
        let confidence: Vec<f32> = best
            .par_iter()
            .map(|&b| if b > floor { b / (b + typical) } else { 0.0 })
            .collect();
        drop(best);
        // Confidence-weighted smoothing; featureless areas are filled from
        // ever wider surroundings.
        let mut depth = vec![f32::NAN; w * h];
        let mut sigma = self.options.smoothing.max(0.5);
        while depth.par_iter().any(|d| d.is_nan()) && sigma < (w.max(h) as f32) * 4.0 {
            let weighted = raw
                .par_iter()
                .zip(&confidence)
                .map(|(d, c)| d * c)
                .collect();
            let numerator = gaussian_blur_owned(weighted, w, h, sigma);
            let denominator = gaussian_blur(&confidence, w, h, sigma);
            (&mut depth, &numerator, &denominator)
                .into_par_iter()
                .for_each(|(d, &numerator, &denominator)| {
                    if d.is_nan() && denominator > 1e-3 {
                        *d = numerator / denominator;
                    }
                });
            sigma *= 8.0;
        }
        drop((raw, confidence));
        depth.par_iter_mut().for_each(|d| {
            if d.is_nan() {
                *d = last / 2.0;
            }
        });
        let composite = std::mem::take(&mut self.composite);
        let mut filtered = guided_filter(
            &composite,
            &depth,
            w,
            h,
            self.options.radius,
            self.options.edge,
        );
        drop((composite, depth));
        filtered
            .par_iter_mut()
            .for_each(|d| *d = d.clamp(0.0, last));
        self.depth = filtered;
        // The sums of the second pass.
        self.sums = (0..self.channels).map(|_| vec![0.0; w * h]).collect();
        self.total = vec![0.0; w * h];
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
        let last = (self.count.max(2) - 1) as f32;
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
        let depth = &self.depth;
        let planes: Vec<&[f32]> = (0..self.channels).map(|c| frame.plane(c)).collect();
        // The sums in chunks of pixels, each chunk with all of its channels.
        let mut chunks: Vec<Vec<&mut [f32]>> = self
            .total
            .chunks(CHUNK)
            .map(|_| Vec::with_capacity(self.channels))
            .collect();
        for sum in &mut self.sums {
            for (chunk, part) in chunks.iter_mut().zip(sum.chunks_mut(CHUNK)) {
                chunk.push(part);
            }
        }
        self.total
            .par_chunks_mut(CHUNK)
            .zip(chunks)
            .enumerate()
            .for_each(|(n, (total, mut sums))| {
                for (j, total) in total.iter_mut().enumerate() {
                    let i = n * CHUNK + j;
                    if valid.is_some_and(|v| !v[i]) {
                        continue;
                    }
                    let distance = (depth[i] - k).abs();
                    // Linear interpolation between the frames around the depth; a
                    // faint tail lets the nearest covering frame fill borders.
                    let weight = (1.0 - distance).max(0.0) + 1e-6 * (-distance).exp();
                    for (sum, plane) in sums.iter_mut().zip(&planes) {
                        sum[j] += weight * plane[i];
                    }
                    *total += weight;
                }
            });
    }

    /// The fused image.
    ///
    /// # Panics
    ///
    /// Never: the planes have the frame size.
    #[must_use]
    pub fn finish(self) -> Image {
        let n = self.width * self.height;
        // Without a plan nothing was composed: black.
        let (sums, total) = if self.total.is_empty() {
            (
                (0..self.channels).map(|_| vec![0.0; n]).collect(),
                vec![0.0; n],
            )
        } else {
            (self.sums, self.total)
        };
        let planes = sums
            .into_iter()
            .map(|mut sum| {
                sum.par_iter_mut().zip(&total).for_each(|(s, &t)| {
                    *s = if t > 0.0 { *s / t } else { 0.0 };
                });
                sum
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
            fusion.observe(k, &frame(k), None);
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
    fn frames_may_come_outwards_from_a_reference() {
        let mut ordered = DepthMapFusion::new(48, 16, 1, plain());
        for k in 0..3 {
            ordered.observe(k, &frame(k), None);
        }
        ordered.plan();
        let mut outwards = DepthMapFusion::new(48, 16, 1, plain());
        for k in [1, 0, 2] {
            outwards.observe(k, &frame(k), None);
        }
        outwards.plan();
        assert_eq!(ordered.depth(), outwards.depth());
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
        fusion.observe(0, &flat, Some(&[false; 64]));
        fusion.observe(1, &flat, None);
        fusion.observe(2, &flat, None);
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
        fusion.observe(0, &first, None);
        fusion.observe(1, &flat, None);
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
        DepthMapFusion::new(2, 2, 1, plain()).observe(0, &frame(0), None);
    }
}
