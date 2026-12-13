//! `stackwerk stack`: align a focus stack and fuse it into one sharp image.
//!
//! Frames are read one after the other (the Depth Map method reads them
//! twice), so memory stays at the size of a few frames.

use std::io::Write;
use std::path::PathBuf;

use clap::{Args, ValueEnum};
use stackwerk_color::{ColorSpace, OutputProfile};
use stackwerk_fuse::{Method, Preset, Settings};
use stackwerk_pipeline::{
    ExportRequest, Silent, StackRequest, export, export_depth, method_name, stack,
};

use super::align::{AlignmentArgs, align_options, interpolation, summary};
use super::convert::{
    ColorArg, CompressionArg, DepthArg, FormatArg, SubsamplingArg, format_for, output_format,
    profile_for,
};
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
    /// Memory the stacking may use, in GiB: more lets it decode frames ahead.
    #[arg(long, default_value = "4", value_parser = gibibytes)]
    memory: u64,
    #[command(flatten)]
    raw: RawArgs,
}

/// A size in GiB, in bytes.
fn gibibytes(text: &str) -> Result<u64, String> {
    let value: f64 = text
        .parse()
        .map_err(|_| format!("{text:?} is not a number"))?;
    if (f64::MIN_POSITIVE..1e6).contains(&value) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // positive, in range
        Ok((value * f64::from(1u32 << 30)) as u64)
    } else {
        Err(format!("{text} GiB is not a usable memory budget"))
    }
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

pub(crate) fn run(args: &StackArgs, out: &mut dyn Write) -> Result<(), CliError> {
    let format = format_for(&args.output, args.format)?;
    let request = StackRequest {
        inputs: args.inputs.clone(),
        alignment: align_options(&args.alignment)?,
        interpolation: interpolation(args.alignment.interpolation),
        fusion: settings(args),
        depth_map: args.depth_map.is_some(),
        crop: !args.keep_borders,
        decode: args.raw.decode_options(),
        memory_budget: args.memory,
        proxies: false,
        known_alignment: None,
        // Measured: the Depth Map method's second pass is not faster from a
        // disk cache (decoding runs ahead in the background), and writing it
        // costs time and memory.
        cache: None,
    };
    let result = stack(&request, &Silent)?;
    out.write_all(summary(&result.alignment, &args.inputs).as_bytes())?;
    let color = if format == FormatArg::Dng {
        ColorArg::LinearRec2020
    } else {
        args.color_space
    };
    let profile = match color {
        ColorArg::LinearRec2020 => OutputProfile::Space(ColorSpace::LinearRec2020),
        other => profile_for(other, result.info.icc_profile.as_ref()),
    };
    let target = output_format(
        format,
        args.depth,
        args.compression,
        args.quality,
        args.subsampling,
    );
    let export_request = ExportRequest {
        path: args.output.clone(),
        format: target,
        profile,
        strip_personal: args.strip_personal,
    };
    export(&result, &export_request)?;
    let message = format!(
        "Wrote {} ({} × {}, {} of {} frames)\n",
        args.output.display(),
        result.image.width(),
        result.image.height(),
        method_name(result.method),
        result.alignment.frames.len(),
    );
    out.write_all(message.as_bytes())?;
    if let (Some(path), Some(depth)) = (&args.depth_map, &result.depth) {
        export_depth(depth, path)?;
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
