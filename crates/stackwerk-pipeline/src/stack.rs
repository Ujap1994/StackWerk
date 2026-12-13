//! Alignment and fusion of a whole stack.

use std::path::PathBuf;

use stackwerk_align::{
    AlignOptions, Aligner, Interpolation, StackAlignment, Warped, finish, order_frames,
    reference_position, summarize, warp_frame,
};
use stackwerk_core::{Image, Rect};
use stackwerk_fuse::{DepthMapFusion, Method, PyramidFusion, Settings, WeightedFusion};
use stackwerk_io::{DecodeOptions, RawOptions, SourceInfo, subject_distance};

use crate::load::load;
use crate::observer::{Observer, Stage, check};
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
    if inputs.is_empty() {
        return Err(PipelineError::Invalid(
            "a stack needs at least one frame".into(),
        ));
    }
    let count = inputs.len();
    let preview = DecodeOptions {
        raw: RawOptions {
            half_size: true,
            ..decode.raw
        },
    };
    let mut summaries = Vec::with_capacity(count);
    for (i, path) in inputs.iter().enumerate() {
        check(observer)?;
        let (image, info) = load(path, preview)?;
        summaries.push(summarize(
            &image,
            info.exif.as_deref().and_then(subject_distance),
        ));
        observer.progress(Stage::Order, i + 1, count);
    }
    let order = order_frames(&summaries, &options.order)?;
    let position = reference_position(&order, &summaries, options.reference);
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

/// Loads and resamples the frame at `position` (focus order).
fn frame(
    request: &StackRequest,
    alignment: &StackAlignment,
    position: usize,
) -> Result<(Warped, SourceInfo)> {
    let aligned = &alignment.frames[position];
    let (image, info) = load(&request.inputs[aligned.index], request.decode)?;
    Ok((warp_frame(&image, aligned, request.interpolation), info))
}

/// Aligns and fuses a stack.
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
    let alignment = align(
        &request.inputs,
        &request.alignment,
        request.decode,
        observer,
    )?;
    let crop = crop_area(request.crop, alignment.crop)?;
    let settings = request.fusion;
    let count = alignment.frames.len();
    let (width, height) = (alignment.width, alignment.height);
    let mut fusion: Option<Fusion> = None;
    let mut depth: Option<DepthMapFusion> = None;
    let mut reference_info = None;
    for position in 0..count {
        check(observer)?;
        let (warped, info) = frame(request, &alignment, position)?;
        let channels = warped.image.channels();
        if position == alignment.reference {
            reference_info = Some(info);
        }
        let fusion = fusion.get_or_insert_with(|| match settings.method {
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
            Fusion::DepthMap(f) => f.observe(&warped.image, Some(&warped.valid)),
            Fusion::Pyramid(f) => f.add(&warped.image, Some(&warped.valid)),
            Fusion::Weighted(f) => f.add(&warped.image, Some(&warped.valid)),
        }
        if request.depth_map && settings.method != Method::DepthMap {
            depth
                .get_or_insert_with(|| {
                    DepthMapFusion::new(width, height, channels, settings.depth_map)
                })
                .observe(&warped.image, Some(&warped.valid));
        }
        observer.progress(Stage::Fuse, position + 1, count);
    }
    let (image, depth_image) = match fusion.expect("a stack has at least one frame") {
        Fusion::DepthMap(mut f) => {
            f.plan();
            let depth_image = f.depth_image();
            for position in 0..count {
                check(observer)?;
                let (warped, _) = frame(request, &alignment, position)?;
                f.compose(position, &warped.image, Some(&warped.valid));
                observer.progress(Stage::Compose, position + 1, count);
            }
            (f.finish(), Some(depth_image))
        }
        Fusion::Pyramid(f) => (f.finish(), None),
        Fusion::Weighted(f) => (f.finish(), None),
    };
    let depth_image = depth_image.or_else(|| {
        depth.map(|mut d| {
            d.plan();
            d.depth_image()
        })
    });
    let cut = |image: Image| match crop {
        Some(rect) => image.region(rect),
        None => image,
    };
    Ok(StackResult {
        image: cut(image),
        depth: depth_image
            .filter(|_| request.depth_map || settings.method == Method::DepthMap)
            .map(cut),
        alignment,
        info: reference_info.expect("the reference is one of the frames"),
        method: settings.method,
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
