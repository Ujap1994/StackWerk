//! Image decoders and encoders of the StackWerk engine.
//!
//! [`read`] and [`decode`] turn TIFF, JPEG, PNG and WebP files into planar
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
mod error;
mod format;
mod jpeg;
pub mod orientation;
mod png_codec;
mod tiff_codec;
mod webp;

#[cfg(test)]
pub(crate) mod testing;

pub use decode::{Decoded, MAX_PIXELS, SourceInfo, decode, read};
pub use error::IoError;
pub use format::Format;
