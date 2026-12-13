//! Fusion engines of StackWerk: focus measures and the Depth Map, Pyramid and
//! Weighted methods that merge the sharp parts of aligned frames.

// Pixel coordinates move between integer and float types throughout; image
// sizes are far below the limits where this loses precision.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]
// The numerical code follows the papers' notation.
#![allow(clippy::many_single_char_names, clippy::similar_names)]
#![cfg_attr(test, allow(clippy::float_cmp, clippy::unwrap_used))]

pub mod depthmap;
pub mod filters;
pub mod focus;

pub use focus::{FocusMeasure, FocusOptions, focus_map, noise_level};
pub mod guided;
pub mod preset;
pub mod pyramid;
pub mod weighted;

pub use depthmap::{DepthMapFusion, DepthMapOptions};
pub use guided::guided_filter;
pub use preset::{Method, Preset, Settings};
pub use pyramid::{PyramidFusion, PyramidOptions};
pub use weighted::{WeightedFusion, WeightedOptions};
