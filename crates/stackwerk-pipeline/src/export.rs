//! Previews and the export of results.

use std::path::{Path, PathBuf};

use stackwerk_align::Plane;
use stackwerk_color::{ColorSpace, OutputProfile, from_working};
use stackwerk_core::Image;
use stackwerk_io::{
    MetadataPolicy, OutputFormat, OutputMetadata, ProcessingInfo, SampleDepth, Subsampling,
    TiffCompression, encode, output_metadata, write,
};

use crate::stack::{StackResult, method_name};
use crate::{PipelineError, Result};

/// An sRGB JPEG of `image` whose longer side is at most `max_size` pixels.
///
/// # Errors
///
/// If color conversion or encoding fails.
///
/// # Panics
///
/// Never: the reduced planes have matching sizes.
pub fn preview(image: &Image, max_size: usize) -> Result<Vec<u8>> {
    let factor = Plane::factor_for(image.width(), image.height(), max_size);
    let small = if factor > 1 {
        let planes: Vec<Plane> = (0..image.channels())
            .map(|c| Plane::channel(image, c).shrink(factor))
            .collect();
        let (w, h) = (planes[0].width, planes[0].height);
        Image::from_planes(w, h, planes.into_iter().map(|p| p.data).collect())
            .expect("planes of one size")
    } else {
        image.clone()
    };
    let (pixels, icc) = from_working(&small, &OutputProfile::Space(ColorSpace::Srgb))?;
    let metadata = OutputMetadata {
        icc_profile: Some(icc),
        ..OutputMetadata::default()
    };
    Ok(encode(
        &pixels,
        OutputFormat::Jpeg {
            quality: 90,
            subsampling: Subsampling::Half,
        },
        &metadata,
    )?)
}

/// Where and how a result is written.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportRequest {
    /// The file to write.
    pub path: PathBuf,
    /// Format and encoding.
    pub format: OutputFormat,
    /// Output color profile (DNG is always linear Rec. 2020).
    pub profile: OutputProfile,
    /// Remove GPS position, serial numbers and owner names.
    pub strip_personal: bool,
}

/// Writes a stacked result with the reference frame's metadata.
///
/// # Errors
///
/// If DNG is asked for a gray image, or conversion or writing fails.
pub fn export(result: &StackResult, request: &ExportRequest) -> Result<()> {
    let dng = matches!(request.format, OutputFormat::Dng { .. });
    if dng && result.image.channels() != 3 {
        return Err(PipelineError::Invalid(
            "DNG output needs a color image".into(),
        ));
    }
    let profile = if dng {
        OutputProfile::Space(ColorSpace::LinearRec2020)
    } else {
        request.profile.clone()
    };
    let (pixels, icc) = from_working(&result.image, &profile)?;
    let processing = ProcessingInfo {
        method: method_name(result.method).into(),
        parameters: Vec::new(),
        frame_count: result.alignment.frames.len(),
    };
    let policy = MetadataPolicy {
        strip_personal: request.strip_personal,
    };
    let metadata = output_metadata(Some(&result.info), &processing, Some(icc), policy);
    write(&request.path, &pixels, request.format, &metadata)?;
    Ok(())
}

/// Writes a depth map as 16-bit gray data: PNG for `.png`, TIFF otherwise.
///
/// # Errors
///
/// If writing fails.
pub fn export_depth(depth: &Image, path: &Path) -> Result<()> {
    let png = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    let format = if png {
        OutputFormat::Png {
            depth: SampleDepth::Uint16,
        }
    } else {
        OutputFormat::Tiff {
            depth: SampleDepth::Uint16,
            compression: TiffCompression::Deflate,
        }
    };
    write(path, depth, format, &OutputMetadata::default())?;
    Ok(())
}
