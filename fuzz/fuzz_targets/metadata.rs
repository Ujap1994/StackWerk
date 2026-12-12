//! EXIF data of any shape must be copied, filtered or dropped, never crash.
#![no_main]

use libfuzzer_sys::fuzz_target;
use stackwerk_io::{
    Format, MetadataPolicy, ProcessingInfo, SourceColor, SourceInfo, output_metadata,
};

fuzz_target!(|data: &[u8]| {
    let source = SourceInfo {
        format: Format::Jpeg,
        bits_per_sample: 8,
        float: false,
        had_alpha: false,
        icc_profile: None,
        exif: Some(data.to_vec()),
        orientation: 1,
        color: SourceColor::Encoded,
        camera: None,
    };
    for strip_personal in [false, true] {
        let _ = output_metadata(
            Some(&source),
            &ProcessingInfo::default(),
            None,
            MetadataPolicy { strip_personal },
        );
    }
});
