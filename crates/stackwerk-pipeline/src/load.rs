//! Reading a frame into the working space.

use std::path::Path;

use stackwerk_color::{SourceProfile, into_working};
use stackwerk_core::Image;
use stackwerk_io::{DecodeOptions, SourceColor, SourceInfo, read_with};

use crate::Result;

/// Decodes a file and converts it to the linear Rec. 2020 working space.
///
/// # Errors
///
/// If the file cannot be read or decoded, or its color profile is unusable.
pub fn load(path: &Path, options: DecodeOptions) -> Result<(Image, SourceInfo)> {
    let decoded = read_with(path, options)?;
    let source = match decoded.info.color {
        SourceColor::LinearRec2020 => SourceProfile::LinearRec2020,
        SourceColor::Encoded => SourceProfile::from_icc(decoded.info.icc_profile.as_deref()),
    };
    Ok((into_working(decoded.image, &source)?, decoded.info))
}
