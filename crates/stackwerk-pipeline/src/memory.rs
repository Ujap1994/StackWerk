//! The memory budget: how much work runs at the same time.
//!
//! The pipeline keeps a fixed amount of state per pixel (it does not grow
//! with the number of frames). On top of it, every frame that is decoded
//! ahead costs memory. The budget decides how many frames are decoded ahead
//! and how many small frames the ordering pass decodes at the same time.
//! The figures are peak bytes per pixel of 3-channel frames, measured on the
//! reference stack (see `docs/development/profiling.md`).

use stackwerk_fuse::{Method, Settings};

/// The default budget: 4 GiB.
pub const DEFAULT_MEMORY_BUDGET: u64 = 4 << 30;

/// At most this many frames are decoded ahead.
pub const MAX_DECODERS: usize = 2;

/// What decoding one frame ahead costs per pixel: the decoder's own buffers
/// and the finished frame waiting for its turn.
const DECODER: u64 = 30;

/// What decoding a half-size preview costs per preview pixel (the RAW
/// decoder keeps the full sensor data, and the file is read into memory).
const PREVIEW: u64 = 72;

/// At most this many previews are decoded at the same time: more save
/// little time.
pub const MAX_PREVIEW_DECODERS: usize = 4;

/// Peak bytes per pixel of the first pass (alignment and fusion), without
/// decoders.
#[must_use]
pub fn first_pass(settings: &Settings, depth_map: bool) -> u64 {
    let fusion = match settings.method {
        Method::Weighted => 80,
        Method::Pyramid => 115,
        Method::DepthMap => 95,
    };
    // A depth map alongside another method keeps its observations as well.
    let extra = if depth_map && settings.method != Method::DepthMap {
        28
    } else {
        0
    };
    fusion + extra
}

/// Peak bytes per pixel of the Depth Map method's second pass, without
/// decoders.
pub const COMPOSE: u64 = 50;

/// How many frames to decode ahead with `budget` bytes, frames of `pixels`
/// pixels and `resident` bytes per pixel of other state: as many as fit, at
/// most [`MAX_DECODERS`]; none if not even one fits.
#[must_use]
pub fn decoders(budget: u64, pixels: u64, resident: u64) -> usize {
    (1..=MAX_DECODERS)
        .rev()
        .find(|&n| pixels.saturating_mul(resident + n as u64 * DECODER) <= budget)
        .unwrap_or(0)
}

/// How many half-size previews of `pixels` pixels to decode at the same
/// time: as many as fit, at least one and at most `threads` and
/// [`MAX_PREVIEW_DECODERS`].
#[must_use]
pub fn preview_decoders(budget: u64, pixels: u64, threads: usize) -> usize {
    let each = pixels.saturating_mul(PREVIEW).max(1);
    usize::try_from(budget / each)
        .unwrap_or(usize::MAX)
        .clamp(1, threads.clamp(1, MAX_PREVIEW_DECODERS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoders_follow_the_budget() {
        let with = |method| Settings {
            method,
            ..Settings::default()
        };
        let pixels = 33_000_000;
        let weighted = first_pass(&with(Method::Weighted), false);
        assert_eq!(decoders(u64::MAX, pixels, weighted), MAX_DECODERS);
        assert_eq!(decoders(pixels * (weighted + DECODER), pixels, weighted), 1);
        assert_eq!(decoders(pixels * weighted, pixels, weighted), 0);
        assert_eq!(decoders(0, pixels, weighted), 0);
        let pyramid = with(Method::Pyramid);
        assert!(first_pass(&pyramid, false) > weighted);
        assert!(first_pass(&pyramid, true) > first_pass(&pyramid, false));
        let depth = with(Method::DepthMap);
        assert_eq!(first_pass(&depth, true), first_pass(&depth, false));
        assert!(COMPOSE < first_pass(&depth, false));
    }

    #[test]
    fn previews_share_the_budget() {
        assert_eq!(
            preview_decoders(u64::MAX, 8_000_000, 8),
            MAX_PREVIEW_DECODERS
        );
        assert_eq!(preview_decoders(u64::MAX, 8_000_000, 2), 2);
        assert_eq!(preview_decoders(0, 8_000_000, 8), 1);
        assert_eq!(preview_decoders(3 * 8_000_000 * PREVIEW, 8_000_000, 8), 3);
        assert_eq!(preview_decoders(u64::MAX, 0, 0), 1);
    }
}
