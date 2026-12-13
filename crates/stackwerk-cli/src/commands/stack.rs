//! `stackwerk stack`: align a focus stack and fuse it into one sharp image.
//!
//! Frames are read one after the other (the Depth Map method reads them
//! twice), so memory stays at the size of a few frames.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use stackwerk_align::{StackAlignment, Warped, warp_frame};
use stackwerk_color::{ColorSpace, OutputProfile, from_working};
use stackwerk_core::Image;
use stackwerk_fuse::{DepthMapFusion, Method, Preset, PyramidFusion, Settings, WeightedFusion};
use stackwerk_io::{
    DecodeOptions, MetadataPolicy, OutputFormat, OutputMetadata, ProcessingInfo, SampleDepth,
    SourceInfo, TiffCompression, output_metadata, write,
};

use super::align::{AlignmentArgs, BordersArg, align, crop_for, interpolation, summary};
use super::convert::{
    ColorArg, CompressionArg, DepthArg, FormatArg, SubsamplingArg, format_for, output_format,
    profile_for,
};
use super::load;
use crate::{CliError, RawArgs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum MethodArg {
    /// Per-pixel depth: faithful colors on continuous surfaces.
    Depthmap,
    /// Laplacian pyramid: fine overlapping structures such as hairs.
    Pyramid,
    /// Smooth weights: the most natural look on soft subjects.
    Weighted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PresetArg {
    /// Insects and other hairy subjects.
    Insects,
    /// Minerals, textures and continuous surfaces.
    Minerals,
    /// Flowers and other soft subjects.
    Flowers,
    /// Products in the studio.
    Product,
}

/// Arguments of `stackwerk stack`.
#[derive(Debug, Clone, Args)]
pub(crate) struct StackArgs {
    /// The frames of the stack.
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// The result (the format follows the extension unless --format is given).
    #[arg(long, short)]
    output: PathBuf,
    /// Settings for a kind of subject.
    #[arg(long, value_enum)]
    preset: Option<PresetArg>,
    /// Fusion method (overrides the preset's).
    #[arg(long, value_enum)]
    method: Option<MethodArg>,
    /// Smoothing of the weights or of the depth map in pixels.
    #[arg(long)]
    smoothing: Option<f32>,
    /// Radius of the depth map's edge-preserving filter in pixels.
    #[arg(long)]
    radius: Option<usize>,
    /// Also write the depth map (16-bit PNG or TIFF, 0 = first frame).
    #[arg(long)]
    depth_map: Option<PathBuf>,
    /// Keep the borders that not every frame covers instead of cropping.
    #[arg(long)]
    keep_borders: bool,
    #[command(flatten)]
    alignment: AlignmentArgs,
    /// Output format.
    #[arg(long, value_enum)]
    format: Option<FormatArg>,
    /// Bits per sample.
    #[arg(long, value_enum, default_value_t = DepthArg::Sixteen)]
    depth: DepthArg,
    /// TIFF compression.
    #[arg(long, value_enum, default_value_t = CompressionArg::Deflate)]
    compression: CompressionArg,
    /// JPEG quality (1–100).
    #[arg(long, default_value_t = 95, value_parser = clap::value_parser!(u8).range(1..=100))]
    quality: u8,
    /// JPEG chroma subsampling.
    #[arg(long, value_enum, default_value_t = SubsamplingArg::Full)]
    subsampling: SubsamplingArg,
    /// Output color space (DNG is always linear Rec. 2020).
    #[arg(long, value_enum, default_value_t = ColorArg::Srgb)]
    color_space: ColorArg,
    /// Remove GPS position, serial numbers and owner names from the metadata.
    #[arg(long)]
    strip_personal: bool,
    #[command(flatten)]
    raw: RawArgs,
}

/// The fusion settings: preset, then explicit overrides.
fn settings(args: &StackArgs) -> Settings {
    let mut settings = args.preset.map_or_else(Settings::default, |preset| {
        match preset {
            PresetArg::Insects => Preset::Insects,
            PresetArg::Minerals => Preset::Minerals,
            PresetArg::Flowers => Preset::Flowers,
            PresetArg::Product => Preset::Product,
        }
        .settings()
    });
    if let Some(method) = args.method {
        settings.method = match method {
            MethodArg::Depthmap => Method::DepthMap,
            MethodArg::Pyramid => Method::Pyramid,
            MethodArg::Weighted => Method::Weighted,
        };
    }
    if let Some(smoothing) = args.smoothing {
        settings.depth_map.smoothing = smoothing;
        settings.weighted.smoothing = smoothing;
        settings.pyramid.color.smoothing = smoothing;
    }
    if let Some(radius) = args.radius {
        settings.depth_map.radius = radius;
    }
    settings
}

fn method_name(method: Method) -> &'static str {
    match method {
        Method::DepthMap => "depthmap",
        Method::Pyramid => "pyramid",
        Method::Weighted => "weighted",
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
    args: &StackArgs,
    alignment: &StackAlignment,
    position: usize,
    decode: DecodeOptions,
) -> Result<(Warped, SourceInfo), CliError> {
    let aligned = &alignment.frames[position];
    let (image, info) = load(&args.inputs[aligned.index], decode)?;
    let kind = interpolation(args.alignment.interpolation);
    Ok((warp_frame(&image, aligned, kind), info))
}

/// Writes the depth map as 16-bit gray data (no color conversion).
fn write_depth(path: &Path, depth: &Image) -> Result<(), CliError> {
    let format = match format_for(path, None)? {
        FormatArg::Png => OutputFormat::Png {
            depth: SampleDepth::Uint16,
        },
        _ => OutputFormat::Tiff {
            depth: SampleDepth::Uint16,
            compression: TiffCompression::Deflate,
        },
    };
    write(path, depth, format, &OutputMetadata::default())?;
    Ok(())
}

/// The fused image, the depth map (when it was asked for or comes for free)
/// and the reference frame's metadata.
fn fuse(
    args: &StackArgs,
    alignment: &StackAlignment,
    settings: &Settings,
    decode: DecodeOptions,
) -> Result<(Image, Option<Image>, SourceInfo), CliError> {
    let count = alignment.frames.len();
    let (width, height) = (alignment.width, alignment.height);
    let mut fusion: Option<Fusion> = None;
    let mut depth: Option<DepthMapFusion> = None;
    let mut reference_info = None;
    for position in 0..count {
        let (warped, info) = frame(args, alignment, position, decode)?;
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
        if args.depth_map.is_some() && settings.method != Method::DepthMap {
            depth
                .get_or_insert_with(|| {
                    DepthMapFusion::new(width, height, channels, settings.depth_map)
                })
                .observe(&warped.image, Some(&warped.valid));
        }
    }
    let (result, depth_image) = match fusion.expect("a stack has at least one frame") {
        Fusion::DepthMap(mut f) => {
            f.plan();
            let depth_image = f.depth_image();
            for position in 0..count {
                let (warped, _) = frame(args, alignment, position, decode)?;
                f.compose(position, &warped.image, Some(&warped.valid));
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
    Ok((
        result,
        depth_image,
        reference_info.expect("the reference is one of the frames"),
    ))
}

pub(crate) fn run(args: &StackArgs, out: &mut dyn Write) -> Result<(), CliError> {
    let format = format_for(&args.output, args.format)?;
    let decode = args.raw.decode_options();
    let alignment = align(&args.inputs, &args.alignment, decode)?;
    out.write_all(summary(&alignment, &args.inputs).as_bytes())?;
    let borders = if args.keep_borders {
        BordersArg::Keep
    } else {
        BordersArg::Crop
    };
    let crop = crop_for(borders, alignment.crop)?;
    let settings = settings(args);
    let (result, depth_image, info) = fuse(args, &alignment, &settings, decode)?;
    let cut = |image: Image| match crop {
        Some(rect) => image.region(rect),
        None => image,
    };
    let result = cut(result);
    if format == FormatArg::Dng && result.channels() != 3 {
        return Err(CliError::Usage("DNG output needs a color image".into()));
    }
    let color = if format == FormatArg::Dng {
        ColorArg::LinearRec2020
    } else {
        args.color_space
    };
    let profile = match color {
        ColorArg::LinearRec2020 => OutputProfile::Space(ColorSpace::LinearRec2020),
        other => profile_for(other, info.icc_profile.as_ref()),
    };
    let (pixels, icc) = from_working(&result, &profile)?;
    let processing = ProcessingInfo {
        method: method_name(settings.method).into(),
        parameters: vec![
            (
                "smoothing".into(),
                format!("{}", settings.depth_map.smoothing),
            ),
            ("radius".into(), format!("{}", settings.depth_map.radius)),
        ],
        frame_count: alignment.frames.len(),
    };
    let policy = MetadataPolicy {
        strip_personal: args.strip_personal,
    };
    let metadata = output_metadata(Some(&info), &processing, Some(icc), policy);
    let target = output_format(
        format,
        args.depth,
        args.compression,
        args.quality,
        args.subsampling,
    );
    write(&args.output, &pixels, target, &metadata)?;
    let message = format!(
        "Wrote {} ({} × {}, {} of {} frames)
",
        args.output.display(),
        pixels.width(),
        pixels.height(),
        method_name(settings.method),
        alignment.frames.len(),
    );
    out.write_all(message.as_bytes())?;
    if let (Some(path), Some(depth)) = (&args.depth_map, depth_image) {
        write_depth(path, &cut(depth))?;
        writeln!(out, "Wrote {}", path.display())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct Wrapper {
        #[command(flatten)]
        args: StackArgs,
    }

    fn parse(list: &[&str]) -> StackArgs {
        Wrapper::try_parse_from(["stack", "a.tif", "-o", "out.tif"].iter().chain(list))
            .unwrap()
            .args
    }

    #[test]
    fn presets_and_overrides() {
        assert_eq!(settings(&parse(&[])).method, Method::Pyramid);
        let cases = [
            ("insects", Method::Pyramid),
            ("minerals", Method::DepthMap),
            ("flowers", Method::Weighted),
            ("product", Method::DepthMap),
        ];
        for (preset, method) in cases {
            assert_eq!(
                settings(&parse(&["--preset", preset])).method,
                method,
                "{preset}"
            );
        }
        let custom = settings(&parse(&[
            "--preset",
            "flowers",
            "--method",
            "depthmap",
            "--smoothing",
            "4",
            "--radius",
            "9",
        ]));
        assert_eq!(custom.method, Method::DepthMap);
        assert_eq!(
            (
                custom.depth_map.smoothing,
                custom.weighted.smoothing,
                custom.depth_map.radius
            ),
            (4.0, 4.0, 9)
        );
        for (name, method) in [("pyramid", Method::Pyramid), ("weighted", Method::Weighted)] {
            assert_eq!(settings(&parse(&["--method", name])).method, method);
        }
        assert_eq!(
            [Method::DepthMap, Method::Pyramid, Method::Weighted].map(method_name),
            ["depthmap", "pyramid", "weighted"]
        );
    }
}
