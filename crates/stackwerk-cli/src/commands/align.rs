//! `stackwerk align`: align the frames of a focus stack and write them out.
//!
//! The frames are read three times, one after the other, so memory stays at
//! a few frames whatever the stack size: a quick pass for the order, the
//! alignment outwards from the reference, and the resampling.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use serde_json::{Value, json};
use stackwerk_align::{
    AlignOptions, Aligner, Flag, Interpolation, Method, MotionModel, OrderMode, OrderSource,
    ReferenceChoice, StackAlignment, Strategy, coverage_mask, fill_invalid, finish, order_frames,
    reference_position, summarize, warp_frame,
};
use stackwerk_color::{ColorSpace, OutputProfile, from_working};
use stackwerk_core::{Image, Rect};
use stackwerk_io::{
    DecodeOptions, MetadataPolicy, OutputFormat, OutputMetadata, ProcessingInfo, RawOptions,
    SampleDepth, subject_distance, write,
};

use super::convert::{ColorArg, CompressionArg, DepthArg, compression, depth, profile_for};
use super::load;
use crate::{CliError, RawArgs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ModelArg {
    Translation,
    Similarity,
    Affine,
    Homography,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ReferenceArg {
    Middle,
    Sharpest,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum OrderArg {
    /// Focus distance, else sharpness progression.
    Auto,
    /// The order of the inputs.
    Given,
    /// The order of the inputs, reversed.
    Reversed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum StrategyArg {
    Auto,
    Chained,
    Direct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum BordersArg {
    /// Cut every frame to the area all frames cover.
    Crop,
    /// Fill missing borders from the nearest frame towards the reference.
    Fill,
    /// Leave missing borders black.
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum InterpolationArg {
    Bicubic,
    Lanczos3,
    Bilinear,
}

/// How frames are aligned (shared by `align` and `stack`).
#[derive(Debug, Clone, Args)]
pub(crate) struct AlignmentArgs {
    /// How frames may move.
    #[arg(long, value_enum, default_value_t = ModelArg::Similarity)]
    model: ModelArg,
    /// The frame the others are aligned to.
    #[arg(long, value_enum, default_value_t = ReferenceArg::Middle)]
    reference: ReferenceArg,
    /// Frame order.
    #[arg(long, value_enum, default_value_t = OrderArg::Auto)]
    order: OrderArg,
    /// Explicit order as input positions starting at 1, for example 3,1,2
    /// (overrides --order).
    #[arg(long, value_delimiter = ',')]
    manual_order: Option<Vec<usize>>,
    /// Chain neighbors, align directly to the reference, or choose per frame.
    #[arg(long, value_enum, default_value_t = StrategyArg::Auto)]
    strategy: StrategyArg,
    /// Resampling kernel.
    #[arg(long, value_enum, default_value_t = InterpolationArg::Bicubic)]
    pub(crate) interpolation: InterpolationArg,
    /// Do not even out exposure differences (flicker).
    #[arg(long)]
    no_exposure: bool,
    /// Do not correct lateral chromatic aberration.
    #[arg(long)]
    no_chromatic_aberration: bool,
}

/// Arguments of `stackwerk align`.
#[derive(Debug, Clone, Args)]
pub(crate) struct AlignArgs {
    /// The frames of the stack.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// Directory for the aligned frames (without it, only the report is made).
    #[arg(long, short)]
    output: Option<PathBuf>,
    #[command(flatten)]
    alignment: AlignmentArgs,
    /// What happens with borders not every frame covers.
    #[arg(long, value_enum, default_value_t = BordersArg::Crop)]
    borders: BordersArg,
    /// Bits per sample of the TIFF output.
    #[arg(long, value_enum, default_value_t = DepthArg::Sixteen)]
    depth: DepthArg,
    /// TIFF compression.
    #[arg(long, value_enum, default_value_t = CompressionArg::Deflate)]
    compression: CompressionArg,
    /// Output color space.
    #[arg(long, value_enum, default_value_t = ColorArg::Srgb)]
    color_space: ColorArg,
    /// Remove GPS position, serial numbers and owner names from the metadata.
    #[arg(long)]
    strip_personal: bool,
    /// Write the alignment report as JSON.
    #[arg(long)]
    report: Option<PathBuf>,
    /// Write a mask of the area every frame covers (PNG, white = covered).
    #[arg(long)]
    mask: Option<PathBuf>,
    #[command(flatten)]
    raw: RawArgs,
}

/// The alignment options for the arguments.
fn align_options(args: &AlignmentArgs) -> Result<AlignOptions, CliError> {
    let order = match (&args.manual_order, args.order) {
        (Some(positions), _) => {
            if positions.contains(&0) {
                return Err(CliError::Usage("--manual-order counts from 1".into()));
            }
            OrderMode::Manual(positions.iter().map(|p| p - 1).collect())
        }
        (None, OrderArg::Auto) => OrderMode::Auto,
        (None, OrderArg::Given) => OrderMode::AsGiven,
        (None, OrderArg::Reversed) => OrderMode::Reversed,
    };
    Ok(AlignOptions {
        model: match args.model {
            ModelArg::Translation => MotionModel::Translation,
            ModelArg::Similarity => MotionModel::Similarity,
            ModelArg::Affine => MotionModel::Affine,
            ModelArg::Homography => MotionModel::Homography,
        },
        order,
        reference: match args.reference {
            ReferenceArg::Middle => ReferenceChoice::Middle,
            ReferenceArg::Sharpest => ReferenceChoice::Sharpest,
            ReferenceArg::First => ReferenceChoice::First,
            ReferenceArg::Last => ReferenceChoice::Last,
        },
        strategy: match args.strategy {
            StrategyArg::Auto => Strategy::Auto,
            StrategyArg::Chained => Strategy::Chained,
            StrategyArg::Direct => Strategy::Direct,
        },
        exposure: !args.no_exposure,
        chromatic_aberration: !args.no_chromatic_aberration,
    })
}

pub(crate) fn interpolation(arg: InterpolationArg) -> Interpolation {
    match arg {
        InterpolationArg::Bicubic => Interpolation::Bicubic,
        InterpolationArg::Lanczos3 => Interpolation::Lanczos3,
        InterpolationArg::Bilinear => Interpolation::Bilinear,
    }
}

fn method_name(method: Method) -> &'static str {
    match method {
        Method::Reference => "reference",
        Method::Direct => "direct",
        Method::Chained => "chained",
        Method::Coarse => "coarse",
    }
}

fn source_name(source: OrderSource) -> &'static str {
    match source {
        OrderSource::FocusDistance => "focus distance",
        OrderSource::Sharpness => "sharpness",
        OrderSource::AsGiven => "as given",
        OrderSource::Reversed => "reversed",
        OrderSource::Manual => "manual",
    }
}

fn flag_name(flag: Flag) -> &'static str {
    match flag {
        Flag::Failed => "failed",
        Flag::LowConfidence => "low-confidence",
        Flag::Jump => "jump",
        Flag::LocalMotion => "local-motion",
    }
}

/// The file name of a path (the whole path if it has none).
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The file stem of a path (`frame` if it has none).
fn stem(path: &Path) -> String {
    path.file_stem()
        .map_or_else(|| "frame".into(), |s| s.to_string_lossy().into_owned())
}

/// Shift at the image center, rotation and scale of each frame.
#[allow(clippy::cast_precision_loss)] // image sizes are far below 2^52
fn motion(alignment: &StackAlignment, position: usize) -> ((f64, f64), f64, f64) {
    let center = (
        (alignment.width as f64 - 1.0) / 2.0,
        (alignment.height as f64 - 1.0) / 2.0,
    );
    let transform = &alignment.frames[position].transform;
    let (x, y) = transform.apply(center);
    let (rotation, scale) = transform.rotation_and_scale();
    ((x - center.0, y - center.1), rotation, scale)
}

/// The alignment as JSON.
fn report(alignment: &StackAlignment, inputs: &[PathBuf]) -> Value {
    let frames: Vec<Value> = alignment
        .frames
        .iter()
        .enumerate()
        .map(|(position, frame)| {
            let ((dx, dy), rotation, scale) = motion(alignment, position);
            json!({
                "position": position + 1,
                "file": file_name(&inputs[frame.index]),
                "method": method_name(frame.method),
                "correlation": frame.correlation,
                "residual": frame.residual(),
                "shift": [dx, dy],
                "rotation": rotation,
                "scale": scale,
                "matrix": frame.transform.0,
                "exposure": frame.exposure.iter().map(|e| json!({"gain": e.gain, "offset": e.offset})).collect::<Vec<_>>(),
                "chromaticAberration": frame.chromatic.map(|c| json!({
                    "red": {"a": c.red.a, "b": c.red.b},
                    "blue": {"a": c.blue.a, "b": c.blue.b},
                })),
                "flags": frame.flags.iter().map(|f| flag_name(*f)).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "width": alignment.width,
        "height": alignment.height,
        "order": {
            "source": source_name(alignment.order.source),
            "reversed": alignment.order.reversed,
        },
        "reference": file_name(&inputs[alignment.frames[alignment.reference].index]),
        "crop": alignment.crop.map(|r| json!({"x": r.x, "y": r.y, "width": r.width, "height": r.height})),
        "frames": frames,
    })
}

/// A readable summary of the alignment.
pub(crate) fn summary(alignment: &StackAlignment, inputs: &[PathBuf]) -> String {
    let reference = &alignment.frames[alignment.reference];
    let mut text = format!(
        "Order: {}{} · reference: {} ({} of {})\n",
        source_name(alignment.order.source),
        if alignment.order.reversed {
            " (stack was given far to near)"
        } else {
            ""
        },
        file_name(&inputs[reference.index]),
        alignment.reference + 1,
        alignment.frames.len(),
    );
    for (position, frame) in alignment.frames.iter().enumerate() {
        let ((dx, dy), rotation, scale) = motion(alignment, position);
        let flags: Vec<&str> = frame.flags.iter().map(|f| flag_name(*f)).collect();
        // Writing to a String cannot fail.
        let _ = writeln!(
            text,
            "{:>4}  {:<9} shift {:+7.2} {:+7.2} px  rotation {:+.3}°  scale {:.4}  correlation {:.3}  {}{}",
            position + 1,
            method_name(frame.method),
            dx,
            dy,
            rotation,
            scale,
            frame.correlation,
            file_name(&inputs[frame.index]),
            if flags.is_empty() {
                String::new()
            } else {
                format!("  [{}]", flags.join(", "))
            },
        );
    }
    text.push_str(&alignment.crop.map_or_else(
        || "Common area: none\n".to_owned(),
        |r| {
            format!(
                "Common area: {} × {} at ({}, {})\n",
                r.width, r.height, r.x, r.y
            )
        },
    ));
    text
}

/// The crop for the border mode, or an error when cropping is impossible.
pub(crate) fn crop_for(
    borders: BordersArg,
    common: Option<Rect>,
) -> Result<Option<Rect>, CliError> {
    match (borders, common) {
        (BordersArg::Crop, Some(rect)) => Ok(Some(rect)),
        (BordersArg::Crop, None) => Err(CliError::Usage(
            "the frames have no area in common: use --borders fill or keep".into(),
        )),
        _ => Ok(None),
    }
}

/// Aligns the stack (passes 1 and 2).
pub(crate) fn align(
    inputs: &[PathBuf],
    alignment: &AlignmentArgs,
    decode: DecodeOptions,
) -> Result<StackAlignment, CliError> {
    let options = align_options(alignment)?;
    let preview = DecodeOptions {
        raw: RawOptions {
            half_size: true,
            ..decode.raw
        },
    };
    let mut summaries = Vec::with_capacity(inputs.len());
    for path in inputs {
        let (image, info) = load(path, preview)?;
        summaries.push(summarize(
            &image,
            info.exif.as_deref().and_then(subject_distance),
        ));
    }
    let order =
        order_frames(&summaries, &options.order).map_err(|e| CliError::Usage(e.to_string()))?;
    let position = reference_position(&order, &summaries, options.reference);
    let first = order.order[position];
    let (reference, _) = load(&inputs[first], decode)?;
    let (width, height) = (reference.width(), reference.height());
    let mut aligner = Aligner::new(&reference, first, &options);
    drop(reference);
    let mut frames = Vec::with_capacity(inputs.len());
    for &index in order.order[..position].iter().rev() {
        frames.push(aligner.next(&load(&inputs[index], decode)?.0, index)?);
    }
    frames.reverse();
    frames.push(aligner.reference().clone());
    aligner.restart();
    for &index in &order.order[position + 1..] {
        frames.push(aligner.next(&load(&inputs[index], decode)?.0, index)?);
    }
    Ok(finish(width, height, order, position, frames))
}

/// Resamples and writes every frame (pass 3), outwards from the reference so
/// missing borders can be filled from the neighbor towards it.
fn write_frames(
    args: &AlignArgs,
    alignment: &StackAlignment,
    directory: &Path,
    decode: DecodeOptions,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let crop = crop_for(args.borders, alignment.crop)?;
    std::fs::create_dir_all(directory)?;
    let count = alignment.frames.len();
    let digits = count.to_string().len().max(3);
    let kind = interpolation(args.alignment.interpolation);
    let processing = ProcessingInfo {
        method: "align".into(),
        parameters: vec![(
            "model".into(),
            format!("{:?}", args.alignment.model).to_lowercase(),
        )],
        frame_count: count,
    };
    let policy = MetadataPolicy {
        strip_personal: args.strip_personal,
    };
    let format = OutputFormat::Tiff {
        depth: depth(args.depth),
        compression: compression(args.compression),
    };
    let reference = alignment.reference;
    let (mut neighbor, mut reference_image): (Option<Image>, Option<Image>) = (None, None);
    for position in (0..=reference).rev().chain(reference + 1..count) {
        if position == reference + 1 {
            neighbor = reference_image.take();
        }
        let frame = &alignment.frames[position];
        let path = &args.inputs[frame.index];
        let (image, info) = load(path, decode)?;
        let mut warped = warp_frame(&image, frame, kind);
        if args.borders == BordersArg::Fill {
            if let Some(source) = &neighbor {
                fill_invalid(&mut warped.image, &warped.valid, source);
            }
            if position == reference {
                reference_image = Some(warped.image.clone());
            }
            neighbor = Some(warped.image.clone());
        }
        let result = match crop {
            Some(rect) => warped.image.region(rect),
            None => warped.image,
        };
        let (encoded, icc) = from_working(
            &result,
            &profile_for(args.color_space, info.icc_profile.as_ref()),
        )?;
        let metadata = stackwerk_io::output_metadata(Some(&info), &processing, Some(icc), policy);
        let stem = stem(path);
        let target = directory.join(format!("{:0digits$}-{stem}.tif", position + 1));
        write(&target, &encoded, format, &metadata)?;
        writeln!(out, "Wrote {}", target.display())?;
    }
    Ok(())
}

/// Writes the coverage mask as an 8-bit gray PNG.
fn write_mask(alignment: &StackAlignment, path: &Path) -> Result<(), CliError> {
    let transforms: Vec<_> = alignment.frames.iter().map(|f| f.transform).collect();
    let mask = coverage_mask(&transforms, alignment.width, alignment.height);
    let plane = mask
        .iter()
        .map(|&covered| if covered { 1.0 } else { 0.0 })
        .collect();
    let image = Image::from_planes(alignment.width, alignment.height, vec![plane])
        .expect("the mask has the frame size");
    let (encoded, icc) = from_working(&image, &OutputProfile::Space(ColorSpace::Srgb))?;
    let metadata = OutputMetadata {
        icc_profile: Some(icc),
        ..OutputMetadata::default()
    };
    write(
        path,
        &encoded,
        OutputFormat::Png {
            depth: SampleDepth::Uint8,
        },
        &metadata,
    )?;
    Ok(())
}

pub(crate) fn run(args: &AlignArgs, out: &mut dyn Write) -> Result<(), CliError> {
    let decode = args.raw.decode_options();
    let alignment = align(&args.inputs, &args.alignment, decode)?;
    out.write_all(summary(&alignment, &args.inputs).as_bytes())?;
    if let Some(path) = &args.report {
        std::fs::write(path, format!("{:#}\n", report(&alignment, &args.inputs)))?;
    }
    if let Some(path) = &args.mask {
        write_mask(&alignment, path)?;
    }
    if let Some(directory) = &args.output {
        write_frames(args, &alignment, directory, decode, out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use stackwerk_align::{FrameAlignment, FrameOrder, Transform};

    use super::*;

    #[derive(Parser)]
    struct Wrapper {
        #[command(flatten)]
        args: AlignArgs,
    }

    fn parse(list: &[&str]) -> AlignArgs {
        Wrapper::try_parse_from(std::iter::once("align").chain(list.iter().copied()))
            .unwrap()
            .args
    }

    #[test]
    fn maps_every_option() {
        let args = parse(&[
            "a.tif",
            "--model",
            "homography",
            "--reference",
            "last",
            "--order",
            "reversed",
            "--strategy",
            "direct",
            "--no-exposure",
            "--no-chromatic-aberration",
        ]);
        let mapped = align_options(&args.alignment).unwrap();
        assert_eq!(mapped.model, MotionModel::Homography);
        assert_eq!(mapped.reference, ReferenceChoice::Last);
        assert_eq!(mapped.order, OrderMode::Reversed);
        assert_eq!(mapped.strategy, Strategy::Direct);
        assert!(!mapped.exposure);
        assert!(!mapped.chromatic_aberration);
        let cases = [
            (["--model", "translation"], MotionModel::Translation),
            (["--model", "affine"], MotionModel::Affine),
            (["--model", "similarity"], MotionModel::Similarity),
        ];
        for (flags, model) in cases {
            let args = parse(&["a.tif", flags[0], flags[1]]);
            assert_eq!(align_options(&args.alignment).unwrap().model, model);
        }
        for (name, choice) in [
            ("middle", ReferenceChoice::Middle),
            ("sharpest", ReferenceChoice::Sharpest),
            ("first", ReferenceChoice::First),
        ] {
            assert_eq!(
                align_options(&parse(&["a.tif", "--reference", name]).alignment)
                    .unwrap()
                    .reference,
                choice
            );
        }
        for (name, strategy) in [("auto", Strategy::Auto), ("chained", Strategy::Chained)] {
            assert_eq!(
                align_options(&parse(&["a.tif", "--strategy", name]).alignment)
                    .unwrap()
                    .strategy,
                strategy
            );
        }
        assert_eq!(
            align_options(&parse(&["a.tif", "--order", "given"]).alignment)
                .unwrap()
                .order,
            OrderMode::AsGiven
        );
        assert_eq!(
            align_options(&parse(&["a.tif"]).alignment).unwrap().order,
            OrderMode::Auto
        );
        let manual =
            align_options(&parse(&["a.tif", "b.tif", "--manual-order", "2,1"]).alignment).unwrap();
        assert_eq!(manual.order, OrderMode::Manual(vec![1, 0]));
        assert!(matches!(
            align_options(&parse(&["a.tif", "--manual-order", "0"]).alignment),
            Err(CliError::Usage(_))
        ));
        assert_eq!(
            interpolation(InterpolationArg::Bicubic),
            Interpolation::Bicubic
        );
        assert_eq!(
            interpolation(InterpolationArg::Lanczos3),
            Interpolation::Lanczos3
        );
        assert_eq!(
            interpolation(InterpolationArg::Bilinear),
            Interpolation::Bilinear
        );
    }

    #[test]
    fn names() {
        let methods = [
            Method::Reference,
            Method::Direct,
            Method::Chained,
            Method::Coarse,
        ];
        assert_eq!(
            methods.map(method_name),
            ["reference", "direct", "chained", "coarse"]
        );
        let sources = [
            OrderSource::FocusDistance,
            OrderSource::Sharpness,
            OrderSource::AsGiven,
            OrderSource::Reversed,
            OrderSource::Manual,
        ];
        assert_eq!(
            sources.map(source_name),
            [
                "focus distance",
                "sharpness",
                "as given",
                "reversed",
                "manual"
            ]
        );
        let flags = [
            Flag::Failed,
            Flag::LowConfidence,
            Flag::Jump,
            Flag::LocalMotion,
        ];
        assert_eq!(
            flags.map(flag_name),
            ["failed", "low-confidence", "jump", "local-motion"]
        );
        assert_eq!(file_name(Path::new("/")), "/");
        assert_eq!(stem(Path::new("/")), "frame");
        assert_eq!(stem(Path::new("a/b.tif")), "b");
    }

    fn alignment() -> StackAlignment {
        let mut moved = FrameAlignment::reference(1, 1);
        moved.transform = Transform::translation(2.0, -1.0);
        moved.method = Method::Direct;
        moved.flags = vec![Flag::Jump];
        StackAlignment {
            width: 20,
            height: 10,
            order: FrameOrder {
                order: vec![0, 1],
                source: OrderSource::FocusDistance,
                reversed: true,
            },
            reference: 0,
            frames: vec![FrameAlignment::reference(0, 1), moved],
            crop: None,
        }
    }

    #[test]
    fn reports_and_summaries() {
        let inputs = [PathBuf::from("a.tif"), PathBuf::from("b.tif")];
        let alignment = alignment();
        let value = report(&alignment, &inputs);
        assert_eq!(value["frames"][1]["shift"][0], 2.0);
        assert_eq!(value["frames"][1]["flags"][0], "jump");
        assert_eq!(value["crop"], Value::Null);
        assert_eq!(value["frames"][0]["chromaticAberration"], Value::Null);
        let text = summary(&alignment, &inputs);
        assert!(text.contains("far to near"), "{text}");
        assert!(text.contains("[jump]"), "{text}");
        assert!(text.contains("Common area: none"), "{text}");
    }

    #[test]
    fn crops_only_when_possible() {
        let rect = Rect {
            x: 1,
            y: 1,
            width: 5,
            height: 5,
        };
        assert_eq!(crop_for(BordersArg::Crop, Some(rect)).unwrap(), Some(rect));
        assert!(matches!(
            crop_for(BordersArg::Crop, None),
            Err(CliError::Usage(_))
        ));
        assert_eq!(crop_for(BordersArg::Fill, None).unwrap(), None);
        assert_eq!(crop_for(BordersArg::Keep, Some(rect)).unwrap(), None);
    }
}
