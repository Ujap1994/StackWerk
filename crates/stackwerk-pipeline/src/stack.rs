//! Alignment and fusion of a whole stack.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rayon::prelude::*;
use stackwerk_align::FrameSummary;
use stackwerk_align::{
    AlignOptions, Aligner, FrameAlignment, FrameOrder, Interpolation, StackAlignment, Warped,
    finish, order_frames, reference_position, summarize, warp_frame,
};
use stackwerk_core::{Image, Rect};
use stackwerk_fuse::{DepthMapFusion, Method, PyramidFusion, Settings, WeightedFusion};
use stackwerk_io::{DecodeOptions, Format, RawOptions, SourceInfo, subject_distance};

use crate::cache::{FrameCache, load_cached};
use crate::load::load;
use crate::memory::{self, DEFAULT_MEMORY_BUDGET};
use crate::observer::{Observer, Stage, check};
use crate::proxy::{self, Proxies};
use crate::{PipelineError, Result};

/// A stable name of a fusion method.
#[must_use]
pub fn method_name(method: Method) -> &'static str {
    match method {
        Method::DepthMap => "depthmap",
        Method::Pyramid => "pyramid",
        Method::Weighted => "weighted",
    }
}

/// The sharpness summary of a frame decoded for ordering, the pixels of
/// that preview and the pixels of the full frame.
fn preview_summary(path: &Path, preview: DecodeOptions) -> Result<(FrameSummary, u64, u64)> {
    let (image, info) = load(path, preview)?;
    let summary = summarize(&image, info.exif.as_deref().and_then(subject_distance));
    let pixels = image.pixel_count() as u64;
    // RAW files are decoded at half size for ordering: four times the pixels.
    let full = pixels << (2 * u32::from(info.format == Format::Raw));
    Ok((summary, pixels, full))
}

/// The order of the frames, the position of the reference and the pixels of
/// a full frame: a quick pass with RAW files at half size, several frames at
/// a time as the memory budget allows.
fn order_pass(
    inputs: &[PathBuf],
    options: &AlignOptions,
    decode: DecodeOptions,
    budget: u64,
    observer: &dyn Observer,
) -> Result<(FrameOrder, usize, u64)> {
    let Some((first, rest)) = inputs.split_first() else {
        return Err(PipelineError::Invalid(
            "a stack needs at least one frame".into(),
        ));
    };
    let count = inputs.len();
    let preview = DecodeOptions {
        raw: RawOptions {
            half_size: true,
            ..decode.raw
        },
    };
    check(observer)?;
    let (summary, preview_pixels, pixels) = preview_summary(first, preview)?;
    observer.progress(Stage::Order, 1, count);
    let done = Mutex::new(1);
    let threads = memory::preview_decoders(budget, preview_pixels, rayon::current_num_threads());
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .expect("threads for the ordering pass");
    let others: Vec<FrameSummary> = pool.install(|| {
        rest.par_iter()
            .map(|path| {
                check(observer)?;
                let (summary, ..) = preview_summary(path, preview)?;
                let mut done = done.lock().expect("progress lock");
                *done += 1;
                observer.progress(Stage::Order, *done, count);
                Ok(summary)
            })
            .collect::<Result<_>>()
    })?;
    let summaries: Vec<FrameSummary> = std::iter::once(summary).chain(others).collect();
    let order = order_frames(&summaries, &options.order)?;
    let position = reference_position(&order, &summaries, options.reference);
    Ok((order, position, pixels))
}

/// Puts the frames in order and aligns them: a quick pass (RAW files at half
/// size) for the order, then the alignment outwards from the reference.
///
/// # Errors
///
/// Without frames, if a frame cannot be read or aligned, or the observer
/// cancels.
pub fn align(
    inputs: &[PathBuf],
    options: &AlignOptions,
    decode: DecodeOptions,
    observer: &dyn Observer,
) -> Result<StackAlignment> {
    let (order, position, _) =
        order_pass(inputs, options, decode, DEFAULT_MEMORY_BUDGET, observer)?;
    let count = inputs.len();
    let first = order.order[position];
    let (reference, _) = load(&inputs[first], decode)?;
    let (width, height) = (reference.width(), reference.height());
    let mut aligner = Aligner::new(&reference, first, options);
    drop(reference);
    let mut done = 1;
    observer.progress(Stage::Align, done, count);
    let mut frames = Vec::with_capacity(count);
    let mut next = |index: usize, aligner: &mut Aligner| -> Result<()> {
        check(observer)?;
        frames.push(aligner.next(&load(&inputs[index], decode)?.0, index)?);
        done += 1;
        observer.progress(Stage::Align, done, count);
        Ok(())
    };
    for &index in order.order[..position].iter().rev() {
        next(index, &mut aligner)?;
    }
    aligner.restart();
    let before = position;
    for &index in &order.order[position + 1..] {
        next(index, &mut aligner)?;
    }
    frames[..before].reverse();
    frames.insert(before, aligner.reference().clone());
    Ok(finish(width, height, order, position, frames))
}

/// What to stack and how.
#[derive(Debug, Clone, PartialEq)]
pub struct StackRequest {
    /// The frames (their order may still change with `alignment.order`).
    pub inputs: Vec<PathBuf>,
    /// Alignment options.
    pub alignment: AlignOptions,
    /// Resampling kernel.
    pub interpolation: Interpolation,
    /// Fusion method and parameters.
    pub fusion: Settings,
    /// Also make the depth map (it comes for free with the Depth Map method).
    pub depth_map: bool,
    /// Crop to the area every frame covers.
    pub crop: bool,
    /// RAW decoding.
    pub decode: DecodeOptions,
    /// Memory the pipeline may use, in bytes (it decides how many frames are
    /// decoded at the same time; see [`memory`](crate::memory)).
    pub memory_budget: u64,
    /// Keep proxies of the aligned frames for fast previews of other fusion
    /// settings (see [`Proxies`]).
    pub proxies: bool,
    /// The alignment of these frames from an earlier stack with the same
    /// alignment options: ordering and aligning are skipped.
    pub known_alignment: Option<StackAlignment>,
    /// A disk cache for frames that are read more than once.
    pub cache: Option<Arc<FrameCache>>,
}

/// A stacked result in the working space.
#[derive(Debug, Clone, PartialEq)]
pub struct StackResult {
    /// The fused image.
    pub image: Image,
    /// The depth map (0 = first frame, 1 = last frame), if made.
    pub depth: Option<Image>,
    /// How the frames were aligned.
    pub alignment: StackAlignment,
    /// Metadata of the reference frame.
    pub info: SourceInfo,
    /// The fusion method used.
    pub method: Method,
    /// Proxies of the aligned frames, if asked for.
    pub proxies: Option<Proxies>,
}

/// The crop of the result: the common area when asked for.
fn crop_area(crop: bool, common: Option<Rect>) -> Result<Option<Rect>> {
    match (crop, common) {
        (false, _) => Ok(None),
        (true, Some(rect)) => Ok(Some(rect)),
        (true, None) => Err(PipelineError::Invalid(
            "the frames have no area in common".into(),
        )),
    }
}

/// The fusion that runs in the first pass.
enum Fusion {
    DepthMap(DepthMapFusion),
    Pyramid(PyramidFusion),
    Weighted(WeightedFusion),
}

/// The fusion of the first pass, plus a depth map when one is wanted but
/// the method does not make it; both start with the first frame.
struct Fusing {
    settings: Settings,
    want_depth: bool,
    fusion: Option<Fusion>,
    depth: Option<DepthMapFusion>,
}

impl Fusing {
    /// Adds the resampled frame at focus position `at`.
    fn add(&mut self, at: usize, warped: Warped) {
        let Warped { image, valid } = warped;
        let valid = Some(valid.as_slice());
        let (width, height, channels) = (image.width(), image.height(), image.channels());
        let settings = self.settings;
        if self.want_depth && settings.method != Method::DepthMap {
            self.depth
                .get_or_insert_with(|| {
                    DepthMapFusion::new(width, height, channels, settings.depth_map)
                })
                .observe(at, &image, valid);
        }
        let fusion = self.fusion.get_or_insert_with(|| match settings.method {
            Method::DepthMap => Fusion::DepthMap(DepthMapFusion::new(
                width,
                height,
                channels,
                settings.depth_map,
            )),
            Method::Pyramid => Fusion::Pyramid(PyramidFusion::new(
                width,
                height,
                channels,
                settings.pyramid,
            )),
            Method::Weighted => Fusion::Weighted(WeightedFusion::new(
                width,
                height,
                channels,
                settings.weighted,
            )),
        });
        match fusion {
            Fusion::DepthMap(f) => f.observe(at, &image, valid),
            Fusion::Pyramid(f) => f.add_owned(image, valid),
            Fusion::Weighted(f) => f.add(&image, valid),
        }
    }
}

impl Fusing {
    /// The fused image and the depth map, if one was made (the Depth Map
    /// method composes its image in a second pass).
    fn finish(
        self,
        compose: impl FnOnce(DepthMapFusion) -> Result<(Image, Image)>,
    ) -> Result<(Image, Option<Image>)> {
        let (image, depth) = match self.fusion.expect("a stack has at least one frame") {
            Fusion::DepthMap(fusion) => {
                let (image, depth) = compose(fusion)?;
                (image, Some(depth))
            }
            Fusion::Pyramid(fusion) => (fusion.finish(), None),
            Fusion::Weighted(fusion) => (fusion.finish(), None),
        };
        let depth = depth.or_else(|| {
            self.depth.map(|mut fusion| {
                fusion.plan();
                fusion.depth_image()
            })
        });
        Ok((image, depth))
    }
}

/// Where each frame goes: from a known alignment, or by aligning it.
struct Placing<'a> {
    known: Option<&'a StackAlignment>,
    options: &'a AlignOptions,
    /// Position of the reference in focus order.
    position: usize,
    aligner: Option<Aligner>,
}

impl Placing<'_> {
    /// The alignment of the frame at focus position `at` (input `index`);
    /// frames come outwards from the reference.
    fn place(&mut self, at: usize, index: usize, image: &Image) -> Result<FrameAlignment> {
        if let Some(known) = self.known {
            return Ok(known.frames[at].clone());
        }
        if let Some(running) = self.aligner.as_mut() {
            if at == self.position + 1 {
                running.restart();
            }
            return Ok(running.next(image, index)?);
        }
        let first = Aligner::new(image, index, self.options);
        let own = first.reference().clone();
        self.aligner = Some(first);
        Ok(own)
    }
}

/// Positions in focus order from the reference outwards: r, r − 1, …, 0,
/// r + 1, …, n − 1. Each frame's neighbor towards the reference comes right
/// before it, which chaining and the depth map need.
fn outwards(position: usize, count: usize) -> Vec<usize> {
    (0..=position).rev().chain(position + 1..count).collect()
}

/// Decodes the frames at `positions` (focus order) and hands them to `work`
/// in that order; stops at the first error or when the observer cancels.
/// `decoders` background threads decode ahead and take turns, each holding
/// at most one finished frame; without decoders, decoding and work alternate.
/// Frames come through the request's cache, if it has one.
fn each_frame(
    request: &StackRequest,
    order: &FrameOrder,
    positions: &[usize],
    decoders: usize,
    observer: &dyn Observer,
    mut work: impl FnMut(usize, Image, SourceInfo) -> Result<()>,
) -> Result<()> {
    let (decode, cache) = (request.decode, request.cache.as_deref());
    let path = |position: usize| request.inputs[order.order[position]].as_path();
    if decoders == 0 {
        for &position in positions {
            check(observer)?;
            let (image, info) = load_cached(path(position), decode, cache)?;
            work(position, image, info)?;
        }
        return Ok(());
    }
    std::thread::scope(|scope| {
        let receivers: Vec<_> = (0..decoders)
            .map(|first| {
                // A rendezvous channel: a decoder holds one finished frame at most.
                let (sender, receiver) = std::sync::mpsc::sync_channel(0);
                scope.spawn(move || {
                    for &position in positions.iter().skip(first).step_by(decoders) {
                        let loaded = load_cached(path(position), decode, cache)
                            .map(|(image, info)| (position, image, info));
                        let failed = loaded.is_err();
                        // A dropped receiver (cancellation, error) ends the thread.
                        if sender.send(loaded).is_err() || failed {
                            return;
                        }
                    }
                });
                receiver
            })
            .collect();
        for turn in 0..positions.len() {
            check(observer)?;
            let (position, image, info) = receivers[turn % decoders]
                .recv()
                .expect("a decoder sends each of its frames or an error")?;
            work(position, image, info)?;
        }
        Ok(())
    })
}

/// The second pass of the Depth Map method: plans the depth map and
/// composes the result from the frames read once more.
fn compose_pass(
    mut fusion: DepthMapFusion,
    request: &StackRequest,
    alignment: &StackAlignment,
    sequence: &[usize],
    decoders: usize,
    observer: &dyn Observer,
) -> Result<(Image, Image)> {
    fusion.plan();
    let depth_image = fusion.depth_image();
    let count = sequence.len();
    let mut composed = 0;
    each_frame(
        request,
        &alignment.order,
        sequence,
        decoders,
        observer,
        |at, image, _| {
            let warped = warp_frame(image, &alignment.frames[at], request.interpolation);
            fusion.compose(at, &warped.image, Some(&warped.valid));
            composed += 1;
            observer.progress(Stage::Compose, composed, count);
            Ok(())
        },
    )?;
    Ok((fusion.finish(), depth_image))
}

/// The frame order, the position of the reference and the pixels of a
/// frame: from a known alignment, or from the ordering pass.
fn ordering(request: &StackRequest, observer: &dyn Observer) -> Result<(FrameOrder, usize, u64)> {
    match &request.known_alignment {
        Some(known) => Ok((
            known.order.clone(),
            known.reference,
            (known.width * known.height) as u64,
        )),
        None => order_pass(
            &request.inputs,
            &request.alignment,
            request.decode,
            request.memory_budget,
            observer,
        ),
    }
}

/// Aligns and fuses a stack. After a quick pass for the order, every frame
/// is read once (the Depth Map method reads them twice): it is aligned,
/// resampled and fused right away, while the next frame is being decoded.
///
/// # Errors
///
/// As [`align`], and if cropping is asked for but the frames have no area
/// in common.
///
/// # Panics
///
/// Never: a stack has at least one frame and its reference among them.
pub fn stack(request: &StackRequest, observer: &dyn Observer) -> Result<StackResult> {
    let (order, position, pixels) = ordering(request, observer)?;
    let count = order.order.len();
    // Proxies take their share of the budget first.
    let budget = request
        .memory_budget
        .saturating_sub(u64::from(request.proxies) * proxy::MAX_BYTES);
    let decoders = memory::decoders(
        budget,
        pixels,
        memory::first_pass(&request.fusion, request.depth_map),
    );
    let sequence = outwards(position, count);
    let settings = request.fusion;
    let mut placing = Placing {
        known: request.known_alignment.as_ref(),
        options: &request.alignment,
        position,
        aligner: None,
    };
    let mut frames: Vec<Option<FrameAlignment>> = vec![None; count];
    let mut fusing = Fusing {
        settings,
        want_depth: request.depth_map,
        fusion: None,
        depth: None,
    };
    let mut reference_info = None;
    let mut size = (0, 0);
    let mut proxies: Option<Proxies> = None;
    let mut done = 0;
    each_frame(
        request,
        &order,
        &sequence,
        decoders,
        observer,
        |at, image, info| {
            let index = order.order[at];
            if reference_info.is_none() {
                size = (image.width(), image.height());
                reference_info = Some(info);
            }
            let placement = placing.place(at, index, &image)?;
            let warped = warp_frame(image, &placement, request.interpolation);
            if request.proxies {
                let (w, h) = size;
                proxies
                    .get_or_insert_with(|| Proxies::new(w, h, count))
                    .add(at, &warped);
            }
            fusing.add(at, warped);
            frames[at] = Some(placement);
            done += 1;
            observer.progress(Stage::Fuse, done, count);
            Ok(())
        },
    )?;
    // The aligner's frames are not needed any more.
    drop(placing);
    let alignment = match request.known_alignment.clone() {
        Some(known) => known,
        None => finish(
            size.0,
            size.1,
            order,
            position,
            frames.into_iter().flatten().collect(),
        ),
    };
    if let Some(proxies) = proxies.as_mut() {
        proxies.set_crop(alignment.crop);
    }
    let crop = crop_area(request.crop, alignment.crop)?;
    let (image, depth_image) = fusing.finish(|fusion| {
        let decoders = memory::decoders(budget, pixels, memory::COMPOSE);
        compose_pass(fusion, request, &alignment, &sequence, decoders, observer)
    })?;
    let cut = |image: Image| match crop {
        Some(rect) => image.region(rect),
        None => image,
    };
    Ok(StackResult {
        image: cut(image),
        depth: depth_image.map(cut),
        alignment,
        info: reference_info.expect("the reference is one of the frames"),
        method: settings.method,
        proxies,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_only_when_possible() {
        let rect = Rect {
            x: 1,
            y: 2,
            width: 3,
            height: 4,
        };
        assert_eq!(crop_area(false, Some(rect)).unwrap(), None);
        assert_eq!(crop_area(true, Some(rect)).unwrap(), Some(rect));
        assert!(matches!(
            crop_area(true, None),
            Err(PipelineError::Invalid(_))
        ));
        let names = [Method::DepthMap, Method::Pyramid, Method::Weighted].map(method_name);
        assert_eq!(names, ["depthmap", "pyramid", "weighted"]);
    }
}
