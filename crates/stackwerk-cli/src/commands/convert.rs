//! `stackwerk convert`: decode, color-manage and encode one image.

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use stackwerk_color::{ColorSpace, OutputProfile, SourceProfile, from_working, to_working};
use stackwerk_io::{
    MetadataPolicy, OutputFormat, ProcessingInfo, SampleDepth, SourceColor, Subsampling,
    TiffCompression, output_metadata, read_with, write,
};

use crate::{CliError, RawArgs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum FormatArg {
    Tiff,
    Png,
    Jpeg,
    Dng,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum DepthArg {
    #[value(name = "8")]
    Eight,
    #[value(name = "16")]
    Sixteen,
    /// 32-bit float (TIFF and DNG).
    #[value(name = "32")]
    Float,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CompressionArg {
    None,
    Lzw,
    Deflate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SubsamplingArg {
    #[value(name = "444")]
    Full,
    #[value(name = "422")]
    Half,
    #[value(name = "420")]
    Quarter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ColorArg {
    Srgb,
    DisplayP3,
    AdobeRgbCompatible,
    Prophoto,
    LinearRec2020,
    /// The input's own ICC profile (sRGB if it has none).
    Source,
}

/// Arguments of `stackwerk convert`.
#[derive(Debug, Clone, Args)]
pub(crate) struct ConvertArgs {
    /// The image to read.
    input: PathBuf,
    /// The file to write (the format follows its extension unless --format is given).
    output: PathBuf,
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

/// The output format from the option or the file extension.
fn format_for(path: &Path, explicit: Option<FormatArg>) -> Result<FormatArg, CliError> {
    if let Some(format) = explicit {
        return Ok(format);
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "tif" | "tiff" => Ok(FormatArg::Tiff),
        "png" => Ok(FormatArg::Png),
        "jpg" | "jpeg" => Ok(FormatArg::Jpeg),
        "dng" => Ok(FormatArg::Dng),
        _ => Err(CliError::Usage(format!(
            "cannot tell the output format from \"{}\": use --format",
            path.display()
        ))),
    }
}

fn depth(arg: DepthArg) -> SampleDepth {
    match arg {
        DepthArg::Eight => SampleDepth::Uint8,
        DepthArg::Sixteen => SampleDepth::Uint16,
        DepthArg::Float => SampleDepth::Float32,
    }
}

pub(crate) fn run(args: &ConvertArgs, out: &mut dyn Write) -> Result<(), CliError> {
    let format = format_for(&args.output, args.format)?;
    let decoded = read_with(&args.input, args.raw.decode_options())?;
    let source = match decoded.info.color {
        SourceColor::LinearRec2020 => SourceProfile::LinearRec2020,
        SourceColor::Encoded => SourceProfile::from_icc(decoded.info.icc_profile.as_deref()),
    };
    let working = to_working(&decoded.image, &source)?;
    let profile = match (format, args.color_space) {
        (FormatArg::Dng, _) | (_, ColorArg::LinearRec2020) => {
            OutputProfile::Space(ColorSpace::LinearRec2020)
        }
        (_, ColorArg::Srgb) => OutputProfile::Space(ColorSpace::Srgb),
        (_, ColorArg::DisplayP3) => OutputProfile::Space(ColorSpace::DisplayP3),
        (_, ColorArg::AdobeRgbCompatible) => OutputProfile::Space(ColorSpace::AdobeRgbCompatible),
        (_, ColorArg::Prophoto) => OutputProfile::Space(ColorSpace::ProPhoto),
        (_, ColorArg::Source) => decoded
            .info
            .icc_profile
            .clone()
            .map_or(OutputProfile::Space(ColorSpace::Srgb), OutputProfile::Icc),
    };
    let (image, icc) = from_working(&working, &profile)?;
    if format == FormatArg::Dng && image.channels() != 3 {
        return Err(CliError::Usage("DNG output needs a color image".into()));
    }
    let processing = ProcessingInfo {
        method: "convert".into(),
        parameters: Vec::new(),
        frame_count: 1,
    };
    let policy = MetadataPolicy {
        strip_personal: args.strip_personal,
    };
    let metadata = output_metadata(Some(&decoded.info), &processing, Some(icc), policy);
    let output_format = match format {
        FormatArg::Tiff => OutputFormat::Tiff {
            depth: depth(args.depth),
            compression: match args.compression {
                CompressionArg::None => TiffCompression::None,
                CompressionArg::Lzw => TiffCompression::Lzw,
                CompressionArg::Deflate => TiffCompression::Deflate,
            },
        },
        FormatArg::Png => OutputFormat::Png {
            depth: depth(args.depth),
        },
        FormatArg::Jpeg => OutputFormat::Jpeg {
            quality: args.quality,
            subsampling: match args.subsampling {
                SubsamplingArg::Full => Subsampling::Full,
                SubsamplingArg::Half => Subsampling::Half,
                SubsamplingArg::Quarter => Subsampling::Quarter,
            },
        },
        FormatArg::Dng => OutputFormat::Dng {
            depth: depth(args.depth),
        },
    };
    write(&args.output, &image, output_format, &metadata)?;
    let message = format!(
        "Wrote {} ({} × {}, {output_format:?})\n",
        args.output.display(),
        image.width(),
        image.height(),
    );
    out.write_all(message.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_from_extensions() {
        let cases = [
            ("a.TIF", FormatArg::Tiff),
            ("a.tiff", FormatArg::Tiff),
            ("a.png", FormatArg::Png),
            ("a.jpg", FormatArg::Jpeg),
            ("a.JPEG", FormatArg::Jpeg),
            ("a.dng", FormatArg::Dng),
        ];
        for (name, expected) in cases {
            assert_eq!(
                format_for(Path::new(name), None).unwrap(),
                expected,
                "{name}"
            );
        }
        assert_eq!(
            format_for(Path::new("a.bmp"), Some(FormatArg::Png)).unwrap(),
            FormatArg::Png
        );
        assert!(matches!(
            format_for(Path::new("a.bmp"), None),
            Err(CliError::Usage(_))
        ));
        assert!(format_for(Path::new("noextension"), None).is_err());
    }

    #[test]
    fn depths() {
        assert_eq!(depth(DepthArg::Eight), SampleDepth::Uint8);
        assert_eq!(depth(DepthArg::Sixteen), SampleDepth::Uint16);
        assert_eq!(depth(DepthArg::Float), SampleDepth::Float32);
    }
}
