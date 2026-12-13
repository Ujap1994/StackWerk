//! The commands of the `stackwerk` tool.

pub(crate) mod align;
pub(crate) mod benchmark;
pub(crate) mod convert;
pub(crate) mod info;
pub(crate) mod stack;

use std::path::Path;

use stackwerk_color::{SourceProfile, to_working};
use stackwerk_core::Image;
use stackwerk_io::{DecodeOptions, SourceColor, SourceInfo, read_with};

use crate::CliError;

/// Decodes a file and converts it to the linear Rec. 2020 working space.
pub(crate) fn load(path: &Path, options: DecodeOptions) -> Result<(Image, SourceInfo), CliError> {
    let decoded = read_with(path, options)?;
    let source = match decoded.info.color {
        SourceColor::LinearRec2020 => SourceProfile::LinearRec2020,
        SourceColor::Encoded => SourceProfile::from_icc(decoded.info.icc_profile.as_deref()),
    };
    Ok((to_working(&decoded.image, &source)?, decoded.info))
}
