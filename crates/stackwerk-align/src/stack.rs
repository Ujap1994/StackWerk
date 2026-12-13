//! Aligning a whole stack: frames are processed outwards from the reference,
//! each one aligned to its neighbor (chaining) and, when that is reliable,
//! directly to the reference (which resets drift).

use stackwerk_core::{Image, Rect};

use crate::borders::common_area;
use crate::chromatic::{ChromaticAberration, Radial, estimate_chromatic_aberration};
use crate::coarse::coarse_estimate;
use crate::ecc::{EccOptions, EccResult, MotionModel, Pyramid, refine_levels, refine_pyramids};
use crate::error::AlignError;
use crate::exposure::{BlockMeans, EXPOSURE_SIZE, Exposure, fit_exposure, median};
use crate::order::{
    FrameOrder, FrameSummary, OrderMode, ReferenceChoice, order_frames, reference_position,
    summarize,
};
use crate::plane::Plane;
use crate::transform::Transform;

/// The longer side of the pyramid level the coarse estimate runs on.
const COARSE_SIZE: usize = 512;
/// The longer side of the level used to compare frames tile by tile.
const LOCAL_SIZE: usize = 256;
/// Tiles per side for the local comparison.
const LOCAL_GRID: usize = 4;
/// Direct alignment is trusted from this correlation with the reference on.
const DIRECT_MIN_CORRELATION: f64 = 0.8;
/// Frames below this correlation with their partner are flagged.
const LOW_CONFIDENCE: f64 = 0.6;
/// A drop of tile correlation below the median by this much means something
/// moved between neighboring frames.
const LOCAL_MOTION: f64 = 0.35;
/// Steps between neighbors this much above the typical step are jumps.
const JUMP_MIN_PIXELS: f64 = 2.0;

/// How frames are related to the reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Strategy {
    /// Per frame: direct when reliable, else chained.
    #[default]
    Auto,
    /// Each frame to its neighbor; transforms are composed.
    Chained,
    /// Each frame straight to the reference.
    Direct,
}

/// Options of the stack alignment.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignOptions {
    /// Motion model.
    pub model: MotionModel,
    /// Frame order.
    pub order: OrderMode,
    /// Reference frame.
    pub reference: ReferenceChoice,
    /// Chaining or direct alignment.
    pub strategy: Strategy,
    /// Normalize exposure differences (flicker).
    pub exposure: bool,
    /// Measure and correct lateral chromatic aberration.
    pub chromatic_aberration: bool,
}

impl Default for AlignOptions {
    fn default() -> Self {
        Self {
            model: MotionModel::Similarity,
            order: OrderMode::Auto,
            reference: ReferenceChoice::Middle,
            strategy: Strategy::Auto,
            exposure: true,
            chromatic_aberration: true,
        }
    }
}

/// How a frame's transform was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// The reference itself.
    Reference,
    /// Aligned straight to the reference.
    Direct,
    /// Aligned to its neighbor and composed.
    Chained,
    /// Only the coarse estimate (the refinement failed).
    Coarse,
}

/// Something worth checking about a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    /// The refinement failed; only a coarse estimate is available.
    Failed,
    /// Low correlation with the frame it was aligned to.
    LowConfidence,
    /// A sudden change of position (bumped camera).
    Jump,
    /// Part of the picture changed between neighbors (moving subject).
    LocalMotion,
}

/// The alignment of one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameAlignment {
    /// Input index of the frame.
    pub index: usize,
    /// Reference → frame transform in pixels.
    pub transform: Transform,
    /// Exposure difference per channel.
    pub exposure: Vec<Exposure>,
    /// Lateral chromatic aberration of the frame.
    pub chromatic: Option<ChromaticAberration>,
    /// How the transform was found.
    pub method: Method,
    /// Correlation with the frame it was aligned to (1 = identical).
    pub correlation: f64,
    /// How far the worst tile's correlation with the neighbor falls below
    /// the median tile.
    pub local_drop: f64,
    /// Findings for the report.
    pub flags: Vec<Flag>,
}

impl FrameAlignment {
    /// The alignment of the reference frame itself.
    #[must_use]
    pub fn reference(index: usize, channels: usize) -> Self {
        Self {
            index,
            transform: Transform::IDENTITY,
            exposure: vec![Exposure::NEUTRAL; channels],
            chromatic: None,
            method: Method::Reference,
            correlation: 1.0,
            local_drop: 0.0,
            flags: Vec::new(),
        }
    }

    /// Normalized RMS difference to the partner frame after alignment.
    #[must_use]
    pub fn residual(&self) -> f64 {
        (2.0 * (1.0 - self.correlation)).max(0.0).sqrt()
    }

    /// Whether the report should point at this frame.
    #[must_use]
    pub fn is_outlier(&self) -> bool {
        !self.flags.is_empty()
    }
}

/// The alignment of a whole stack.
#[derive(Debug, Clone, PartialEq)]
pub struct StackAlignment {
    /// Frame width in pixels.
    pub width: usize,
    /// Frame height in pixels.
    pub height: usize,
    /// The frame order.
    pub order: FrameOrder,
    /// Position of the reference in `frames`.
    pub reference: usize,
    /// One alignment per frame, in focus order.
    pub frames: Vec<FrameAlignment>,
    /// The area every frame covers, if any.
    pub crop: Option<Rect>,
}

/// What alignment keeps of a frame.
struct Prepared {
    pyramid: Pyramid,
    low: Vec<BlockMeans>,
}

impl Prepared {
    fn new(image: &Image, factor: usize) -> Self {
        let pyramid = Pyramid::new(&Plane::luminance(image));
        let low = (0..image.channels())
            .map(|c| BlockMeans::new(&Plane::channel(image, c), factor))
            .collect();
        Self { pyramid, low }
    }
}

/// How far the worst textured tile's correlation falls below the median tile.
fn local_drop(template: &Plane, image: &Plane, transform: &Transform) -> f64 {
    let (w, h) = (template.width, template.height);
    let (max_x, max_y) = (image.width as f64 - 1.0, image.height as f64 - 1.0);
    // n, Σt, Σi, Σt², Σi², Σti per tile.
    let mut sums = vec![[0.0f64; 6]; LOCAL_GRID * LOCAL_GRID];
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = transform.apply((x as f64, y as f64));
            if !(fx >= 0.0 && fy >= 0.0 && fx <= max_x && fy <= max_y) {
                continue;
            }
            let (t, i) = (
                f64::from(template.data[y * w + x]),
                f64::from(image.sample(fx, fy)),
            );
            let s = &mut sums[(y * LOCAL_GRID / h) * LOCAL_GRID + x * LOCAL_GRID / w];
            for (k, value) in [1.0, t, i, t * t, i * i, t * i].into_iter().enumerate() {
                s[k] += value;
            }
        }
    }
    let tiles: Vec<(f64, f64)> = sums
        .iter()
        .filter(|s| s[0] >= 16.0)
        .map(|s| {
            let n = s[0];
            let tt = s[3] - s[1] * s[1] / n;
            let ii = s[4] - s[2] * s[2] / n;
            let ti = s[5] - s[1] * s[2] / n;
            (tt / n, ti / (tt * ii).sqrt().max(1e-12))
        })
        .collect();
    let typical = median(&mut tiles.iter().map(|t| t.0).collect::<Vec<_>>());
    let mut textured: Vec<f64> = tiles
        .iter()
        .filter(|t| t.0 >= 0.25 * typical && t.0 > 1e-10)
        .map(|t| t.1)
        .collect();
    if textured.len() < 2 {
        return 0.0;
    }
    let worst = textured.iter().copied().fold(f64::INFINITY, f64::min);
    (median(&mut textured) - worst).max(0.0)
}

/// Whether a direct alignment beats the chained one: it must fit the
/// reference well and, unless the chain is weak, agree with the chain (a
/// large difference means the direct alignment slipped).
fn prefer_direct(correlation: f64, weak_chain: bool, deviation: f64, max_deviation: f64) -> bool {
    correlation >= DIRECT_MIN_CORRELATION && (weak_chain || deviation <= max_deviation)
}

/// Aligns frames one after the other, outwards from the reference, keeping
/// only the reference and the previous frame in memory.
pub struct Aligner {
    options: AlignOptions,
    ecc: EccOptions,
    width: usize,
    height: usize,
    channels: usize,
    factor: usize,
    coarse_level: usize,
    max_deviation: f64,
    reference: Prepared,
    reference_alignment: FrameAlignment,
    neighbor: Option<(Prepared, Transform)>,
}

impl Aligner {
    /// Prepares the reference frame (input index `index`).
    #[must_use]
    pub fn new(reference: &Image, index: usize, options: &AlignOptions) -> Self {
        let (width, height) = (reference.width(), reference.height());
        let factor = Plane::factor_for(width, height, EXPOSURE_SIZE);
        let prepared = Prepared::new(reference, factor);
        let mut reference_alignment = FrameAlignment::reference(index, reference.channels());
        if options.chromatic_aberration {
            reference_alignment.chromatic = estimate_chromatic_aberration(reference);
        }
        Self {
            options: options.clone(),
            ecc: EccOptions {
                model: options.model,
                ..EccOptions::default()
            },
            width,
            height,
            channels: reference.channels(),
            factor,
            coarse_level: prepared.pyramid.level_for(COARSE_SIZE),
            // Direct and chained estimates of a good frame agree to a small
            // fraction of a pixel; larger differences mean the direct one slipped.
            max_deviation: (0.0005 * (width as f64).hypot(height as f64)).max(1.0),
            reference: prepared,
            reference_alignment,
            neighbor: None,
        }
    }

    /// The alignment of the reference frame.
    #[must_use]
    pub fn reference(&self) -> &FrameAlignment {
        &self.reference_alignment
    }

    /// Starts the other direction from the reference.
    pub fn restart(&mut self) {
        self.neighbor = None;
    }

    /// The frame the next one is chained to and its transform.
    fn partner(&self) -> (&Prepared, Transform) {
        self.neighbor
            .as_ref()
            .map_or((&self.reference, Transform::IDENTITY), |(p, t)| (p, *t))
    }

    /// Refines several starting points on the coarse levels and continues
    /// the one that fits best down to full resolution.
    fn best_of(
        &self,
        from: &Prepared,
        prepared: &Prepared,
        candidates: &[Transform],
    ) -> Option<EccResult> {
        let level = self.coarse_level;
        let probe = level.saturating_sub(1);
        let best = candidates
            .iter()
            .filter_map(|&c| {
                refine_levels(&from.pyramid, &prepared.pyramid, c, level, probe, &self.ecc)
            })
            .max_by(|a, b| a.correlation.total_cmp(&b.correlation))?;
        if probe == 0 {
            return Some(best);
        }
        refine_levels(
            &from.pyramid,
            &prepared.pyramid,
            best.transform,
            probe - 1,
            0,
            &self.ecc,
        )
    }

    /// The reference → frame transform of a prepared frame, its correlation
    /// and how it was found. Starting points are the coarse estimate and "no
    /// motion" (relative to the partner): frames of a stack rarely move much,
    /// and the coarse estimate can be fooled when two frames share little
    /// sharp detail.
    fn estimate(&self, prepared: &Prepared) -> (Transform, f64, Method) {
        let (partner, partner_transform) = self.partner();
        let level = self.coarse_level;
        let coarse = |from: &Prepared| {
            let estimate = coarse_estimate(
                from.pyramid.level(level),
                prepared.pyramid.level(level),
                self.options.model,
            );
            estimate.transform.rescaled(f64::from(1u32 << level))
        };
        let direct = |extra: &[Transform]| {
            let mut candidates = vec![coarse(&self.reference), partner_transform];
            candidates.extend_from_slice(extra);
            self.best_of(&self.reference, prepared, &candidates)
        };
        if self.options.strategy == Strategy::Direct {
            return direct(&[]).map_or((partner_transform, 0.0, Method::Coarse), |d| {
                (d.transform, d.correlation, Method::Direct)
            });
        }
        let initial = coarse(partner);
        let chained = self
            .best_of(partner, prepared, &[initial, Transform::IDENTITY])
            .map_or(
                (initial.then(&partner_transform), 0.0, Method::Coarse),
                |r| {
                    (
                        r.transform.then(&partner_transform),
                        r.correlation,
                        Method::Chained,
                    )
                },
            );
        if self.options.strategy == Strategy::Chained {
            return chained;
        }
        // A weak chain gets more starting points for the direct alignment.
        let weak = chained.2 == Method::Coarse || chained.1 < LOW_CONFIDENCE;
        let found = if weak {
            direct(&[chained.0])
        } else {
            refine_pyramids(
                &self.reference.pyramid,
                &prepared.pyramid,
                chained.0,
                level,
                &self.ecc,
            )
        };
        found
            .filter(|d| {
                let deviation = d
                    .transform
                    .corner_distance(&chained.0, self.width, self.height);
                prefer_direct(d.correlation, weak, deviation, self.max_deviation)
            })
            .map_or(chained, |d| (d.transform, d.correlation, Method::Direct))
    }

    /// Aligns the next frame (input index `index`) in the current direction.
    ///
    /// # Errors
    ///
    /// [`AlignError::SizeMismatch`] if the frame differs from the reference
    /// in size or channels.
    pub fn next(&mut self, frame: &Image, index: usize) -> Result<FrameAlignment, AlignError> {
        if (frame.width(), frame.height(), frame.channels())
            != (self.width, self.height, self.channels)
        {
            return Err(AlignError::SizeMismatch {
                index,
                found: format!(
                    "{} × {} × {}",
                    frame.width(),
                    frame.height(),
                    frame.channels()
                ),
                expected: format!("{} × {} × {}", self.width, self.height, self.channels),
            });
        }
        let prepared = Prepared::new(frame, self.factor);
        let (transform, correlation, method) = self.estimate(&prepared);
        let (partner, partner_transform) = self.partner();
        let exposure = (0..self.channels)
            .map(|c| {
                if self.options.exposure {
                    fit_exposure(
                        &self.reference.low[c],
                        &prepared.low[c],
                        &transform,
                        self.factor,
                    )
                } else {
                    Exposure::NEUTRAL
                }
            })
            .collect();
        // Lateral chromatic aberration is a property of the lens; the
        // reference frame's estimate serves every frame (and saves time).
        let chromatic = self.reference_alignment.chromatic;
        let local = partner.pyramid.level_for(LOCAL_SIZE);
        let step = transform.then(&partner_transform.inverse().unwrap_or_default());
        let local_drop = local_drop(
            partner.pyramid.level(local),
            prepared.pyramid.level(local),
            &step.rescaled(1.0 / f64::from(1u32 << local)),
        );
        self.neighbor = Some((prepared, transform));
        Ok(FrameAlignment {
            index,
            transform,
            exposure,
            chromatic,
            method,
            correlation,
            local_drop,
            flags: Vec::new(),
        })
    }
}

/// Completes a stack alignment: flags outliers and finds the common area.
#[must_use]
pub fn finish(
    width: usize,
    height: usize,
    order: FrameOrder,
    reference: usize,
    mut frames: Vec<FrameAlignment>,
) -> StackAlignment {
    let steps: Vec<f64> = frames
        .windows(2)
        .map(|pair| {
            pair[1]
                .transform
                .corner_distance(&pair[0].transform, width, height)
        })
        .collect();
    let typical = median(&mut steps.clone());
    let spread = 1.4826
        * median(
            &mut steps
                .iter()
                .map(|s| (s - typical).abs())
                .collect::<Vec<_>>(),
        );
    let limit = typical + (6.0 * spread).max(JUMP_MIN_PIXELS);
    for (k, frame) in frames.iter_mut().enumerate() {
        if frame.method == Method::Reference {
            continue;
        }
        let mut flags = Vec::new();
        if frame.method == Method::Coarse {
            flags.push(Flag::Failed);
        } else if frame.correlation < LOW_CONFIDENCE {
            flags.push(Flag::LowConfidence);
        }
        // The step to the neighbor on the reference side.
        let toward = if k < reference { k } else { k - 1 };
        if steps[toward] > limit {
            flags.push(Flag::Jump);
        }
        if frame.local_drop > LOCAL_MOTION {
            flags.push(Flag::LocalMotion);
        }
        frame.flags = flags;
    }
    // One lateral chromatic aberration for the stack: the lens hardly changes
    // it from frame to frame, and single frames may lack shared color detail.
    let estimates: Vec<ChromaticAberration> = frames.iter().filter_map(|f| f.chromatic).collect();
    if !estimates.is_empty() {
        let middle = |get: fn(&ChromaticAberration) -> f64| {
            median(&mut estimates.iter().map(get).collect::<Vec<_>>())
        };
        let stack = ChromaticAberration {
            red: Radial {
                a: middle(|c| c.red.a),
                b: middle(|c| c.red.b),
            },
            blue: Radial {
                a: middle(|c| c.blue.a),
                b: middle(|c| c.blue.b),
            },
        };
        for frame in &mut frames {
            frame.chromatic = Some(stack);
        }
    }
    let transforms: Vec<Transform> = frames.iter().map(|f| f.transform).collect();
    let crop = common_area(&transforms, width, height);
    StackAlignment {
        width,
        height,
        order,
        reference,
        frames,
        crop,
    }
}

/// Aligns a stack held in memory. `focus_distances` may be shorter than
/// `images` (missing entries are unknown).
///
/// # Errors
///
/// [`AlignError::Empty`] without frames, [`AlignError::SizeMismatch`] for
/// frames of different sizes, [`AlignError::InvalidOrder`] for a bad manual
/// order.
pub fn align_stack(
    images: &[Image],
    focus_distances: &[Option<f64>],
    options: &AlignOptions,
) -> Result<StackAlignment, AlignError> {
    if images.is_empty() {
        return Err(AlignError::Empty);
    }
    let summaries: Vec<FrameSummary> = images
        .iter()
        .enumerate()
        .map(|(i, image)| summarize(image, focus_distances.get(i).copied().flatten()))
        .collect();
    let order = order_frames(&summaries, &options.order)?;
    let position = reference_position(&order, &summaries, options.reference);
    let first = order.order[position];
    let mut aligner = Aligner::new(&images[first], first, options);
    let mut frames = Vec::with_capacity(images.len());
    for &index in order.order[..position].iter().rev() {
        frames.push(aligner.next(&images[index], index)?);
    }
    frames.reverse();
    frames.push(aligner.reference().clone());
    aligner.restart();
    for &index in &order.order[position + 1..] {
        frames.push(aligner.next(&images[index], index)?);
    }
    Ok(finish(
        images[first].width(),
        images[first].height(),
        order,
        position,
        frames,
    ))
}

#[cfg(test)]
mod tests {
    use stackwerk_lab::{SceneKind, StackConfig, generate, render};

    use super::*;

    fn stack(kind: SceneKind, frames: usize) -> Vec<Image> {
        let truth = render(kind, 192, 144, 3);
        generate(
            &truth,
            &StackConfig {
                frames,
                ..StackConfig::default()
            },
        )
        .frames
    }

    #[test]
    fn aligns_small_stacks_with_every_strategy() {
        let frames = stack(SceneKind::Edges, 5);
        for strategy in [Strategy::Auto, Strategy::Chained, Strategy::Direct] {
            let options = AlignOptions {
                strategy,
                ..AlignOptions::default()
            };
            let alignment = align_stack(&frames, &[], &options).unwrap();
            assert_eq!(alignment.frames.len(), 5);
            assert_eq!(
                alignment.frames[alignment.reference].method,
                Method::Reference
            );
            assert!(alignment.crop.is_some());
            assert!(
                alignment.frames.iter().all(|f| f.chromatic.is_some()),
                "{strategy:?}"
            );
            let expected = match strategy {
                Strategy::Chained => Method::Chained,
                Strategy::Auto | Strategy::Direct => Method::Direct,
            };
            assert!(
                alignment.frames.iter().any(|f| f.method == expected),
                "{strategy:?}"
            );
        }
    }

    #[test]
    fn wide_frames_pick_the_best_start_on_several_levels() {
        let truth = render(SceneKind::Hairs, 1100, 300, 2);
        let frames = generate(
            &truth,
            &StackConfig {
                frames: 2,
                ..StackConfig::default()
            },
        )
        .frames;
        let options = AlignOptions {
            chromatic_aberration: false,
            ..AlignOptions::default()
        };
        let alignment = align_stack(&frames, &[], &options).unwrap();
        assert!(alignment.frames.iter().all(|f| f.method != Method::Coarse));
    }

    #[test]
    fn options_switch_corrections_off() {
        let frames = stack(SceneKind::Hairs, 3);
        let options = AlignOptions {
            exposure: false,
            chromatic_aberration: false,
            ..AlignOptions::default()
        };
        let alignment = align_stack(&frames, &[Some(0.2)], &options).unwrap();
        for frame in &alignment.frames {
            assert!(frame.chromatic.is_none());
            assert!(frame.exposure.iter().all(|e| *e == Exposure::NEUTRAL));
            assert!(frame.residual() >= 0.0);
        }
    }

    #[test]
    fn featureless_frames_fall_back_to_the_coarse_estimate() {
        let flat = vec![Image::from_planes(96, 64, vec![vec![0.4; 96 * 64]; 3]).unwrap(); 3];
        for strategy in [Strategy::Auto, Strategy::Direct] {
            let options = AlignOptions {
                strategy,
                ..AlignOptions::default()
            };
            let alignment = align_stack(&flat, &[], &options).unwrap();
            let failed = alignment
                .frames
                .iter()
                .filter(|f| f.method == Method::Coarse)
                .count();
            assert_eq!(failed, 2, "{strategy:?}");
            assert!(
                alignment
                    .frames
                    .iter()
                    .filter(|f| f.method == Method::Coarse)
                    .all(|f| f.flags.contains(&Flag::Failed))
            );
        }
    }

    #[test]
    fn errors() {
        assert_eq!(
            align_stack(&[], &[], &AlignOptions::default()),
            Err(AlignError::Empty)
        );
        let mut frames = stack(SceneKind::Hairs, 2);
        frames.push(Image::from_planes(8, 8, vec![vec![0.0; 64]; 3]).unwrap());
        let options = AlignOptions {
            order: OrderMode::AsGiven,
            ..AlignOptions::default()
        };
        assert!(matches!(
            align_stack(&frames, &[], &options),
            Err(AlignError::SizeMismatch { index: 2, .. })
        ));
        let options = AlignOptions {
            order: OrderMode::Manual(vec![0, 0, 1]),
            ..AlignOptions::default()
        };
        assert!(matches!(
            align_stack(&frames, &[], &options),
            Err(AlignError::InvalidOrder(_))
        ));
    }

    fn frame(
        index: usize,
        transform: Transform,
        method: Method,
        correlation: f64,
        local_drop: f64,
    ) -> FrameAlignment {
        FrameAlignment {
            transform,
            method,
            correlation,
            local_drop,
            ..FrameAlignment::reference(index, 1)
        }
    }

    #[test]
    fn flags_outliers() {
        let order = FrameOrder {
            order: (0..5).collect(),
            source: crate::order::OrderSource::AsGiven,
            reversed: false,
        };
        let frames = vec![
            frame(
                0,
                Transform::translation(30.0, 0.0),
                Method::Direct,
                0.95,
                0.0,
            ),
            frame(
                1,
                Transform::translation(0.2, 0.0),
                Method::Chained,
                0.4,
                0.0,
            ),
            FrameAlignment::reference(2, 1),
            frame(
                3,
                Transform::translation(-0.2, 0.1),
                Method::Direct,
                0.9,
                0.5,
            ),
            frame(
                4,
                Transform::translation(-0.3, 0.2),
                Method::Coarse,
                0.0,
                0.0,
            ),
        ];
        let alignment = finish(64, 48, order, 2, frames);
        let flags: Vec<&Vec<Flag>> = alignment.frames.iter().map(|f| &f.flags).collect();
        assert_eq!(flags[0], &vec![Flag::Jump]);
        assert_eq!(flags[1], &vec![Flag::LowConfidence]);
        assert_eq!(flags[2], &Vec::<Flag>::new());
        assert_eq!(flags[3], &vec![Flag::LocalMotion]);
        assert_eq!(flags[4], &vec![Flag::Failed]);
        assert!(alignment.frames[0].is_outlier());
        assert!(!alignment.frames[2].is_outlier());
    }

    #[test]
    fn direct_alignment_must_agree_with_the_chain() {
        assert!(prefer_direct(0.9, false, 0.5, 1.0));
        assert!(!prefer_direct(0.9, false, 2.0, 1.0));
        assert!(prefer_direct(0.9, true, 2.0, 1.0));
        assert!(!prefer_direct(0.5, true, 0.0, 1.0));
    }

    #[test]
    fn local_motion_is_measured_per_tile() {
        let scene = Plane::luminance(&render(SceneKind::Texture, 128, 96, 1).sharp);
        let mut moved = scene.clone();
        let other = Plane::luminance(&render(SceneKind::Texture, 128, 96, 9).sharp);
        for y in 0..24 {
            for x in 0..32 {
                moved.data[y * 128 + x] = other.data[y * 128 + x];
            }
        }
        assert!(local_drop(&scene, &moved, &Transform::IDENTITY) > LOCAL_MOTION);
        assert!(local_drop(&scene, &scene, &Transform::IDENTITY) < 0.01);
        let flat = Plane::new(16, 16, vec![0.5; 256]);
        assert_eq!(local_drop(&flat, &flat, &Transform::IDENTITY), 0.0);
        assert_eq!(
            local_drop(&scene, &scene, &Transform::translation(1e4, 0.0)),
            0.0
        );
        assert_eq!(Strategy::default(), Strategy::Auto);
    }
}
