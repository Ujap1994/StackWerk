//! Image decoders and encoders of the StackWerk engine.
//!
//! [`read`] and [`decode`] turn TIFF, JPEG, PNG, WebP and RAW files into planar
//! 32-bit float [`Image`](stackwerk_core::Image)s. Values are normalized to
//! 0..1 but keep the file's tone curve; converting to linear light is the job
//! of the color pipeline. Corrupt or hostile files never panic: every problem
//! becomes an [`IoError`].

// Samples are converted to f32 on purpose: the engine works in 32-bit float.
#![allow(clippy::cast_possible_truncation)]
#![cfg_attr(
    test,
    allow(
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::float_cmp,
        clippy::cast_lossless
    )
)]

mod decode;
mod encode;
mod error;
mod format;
mod jpeg;
mod jpeg_encoder;
mod metadata;
pub mod orientation;
mod png_codec;
mod raw;
mod tiff_codec;
mod tiff_writer;
mod webp;

#[cfg(test)]
pub(crate) mod testing;

pub use decode::{
    DecodeOptions, Decoded, MAX_DECODED_BYTES, MAX_METADATA_BYTES, MAX_PIXELS, SourceColor,
    SourceInfo, decode, decode_with, read, read_with,
};
pub use encode::{OutputFormat, OutputMetadata, SampleDepth, TiffCompression, encode, write};
pub use error::IoError;
pub use format::{Format, RAW_EXTENSIONS};
pub use jpeg_encoder::Subsampling;
pub use metadata::{MetadataPolicy, ProcessingInfo, output_metadata, subject_distance};
pub use stackwerk_libraw::{Demosaic, RawMetadata, RawOptions, libraw_version};
