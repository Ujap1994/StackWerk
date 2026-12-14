//! Frame alignment of the StackWerk engine: frame order, coarse estimates
//! (phase correlation, Fourier–Mellin), ECC refinement, exposure and
//! chromatic-aberration correction, borders and resampling.

// Pixel coordinates move between integer and float types throughout; image
// sizes are far below the limits where this loses precision.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]
// The numerical code follows the papers' notation (x, y, t, i, p, …).
#![allow(clippy::many_single_char_names, clippy::similar_names)]
#![cfg_attr(test, allow(clippy::float_cmp, clippy::unwrap_used))]

pub mod borders;
pub mod chromatic;
pub mod coarse;
pub mod ecc;
pub mod error;
pub mod exposure;
pub mod fourier_mellin;
pub mod order;
pub mod phase;
pub mod plane;
pub mod resample;
pub mod stack;
pub mod transform;

pub use borders::{common_area, coverage_mask, covers, outline};
pub use chromatic::{ChromaticAberration, Radial, estimate_chromatic_aberration};
pub use coarse::{Coarse, coarse_estimate};
pub use ecc::{
    EccOptions, EccResult, MotionModel, Pyramid, refine, refine_levels, refine_pyramids,
};
pub use error::AlignError;
pub use exposure::{BlockMeans, Exposure, fit_exposure};
pub use fourier_mellin::{RotationScale, rotation_and_scale};
pub use order::{
    FrameOrder, FrameSummary, OrderMode, OrderSource, ReferenceChoice, order_frames,
    reference_position, summarize,
};
pub use phase::{Shift, phase_correlation};
pub use plane::Plane;
pub use resample::{Interpolation, Warped, fill_invalid, sample, warp_frame, warp_region};
pub use stack::{
    AlignOptions, Aligner, Flag, FrameAlignment, Method, StackAlignment, Strategy, align_stack,
    finish,
};
pub use transform::Transform;
