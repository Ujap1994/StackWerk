//! StackWerk's quality lab: synthetic focus stacks with known ground truth
//! and the image-quality metrics every alignment and fusion method is
//! measured with (ROADMAP §6.3).

// Pixel coordinates and counts are converted between integer and float types
// throughout; image sizes are far below the limits where this loses precision.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]
#![cfg_attr(test, allow(clippy::float_cmp))]

pub mod filter;
pub mod metrics;
pub mod rng;
pub mod scene;
pub mod stack;
pub mod warp;

pub use metrics::{
    HaloReport, RegistrationError, acutance, halo, mean_delta_e, ms_ssim, psnr, registration_error,
    ssim,
};
pub use rng::Rng;
pub use scene::{GroundTruth, SceneKind, render};
pub use stack::{StackConfig, SyntheticStack, defocus, generate};
pub use warp::Similarity;
