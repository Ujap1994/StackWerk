//! Alignment errors.

/// Why a stack cannot be aligned.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AlignError {
    /// No frames were given.
    #[error("a stack needs at least one frame")]
    Empty,
    /// A frame differs in size or channel count from the reference.
    #[error("frame {index} is {found}, but the reference is {expected}")]
    SizeMismatch {
        /// Input index of the frame.
        index: usize,
        /// Its size, for example `640 × 480 × 3`.
        found: String,
        /// The reference size.
        expected: String,
    },
    /// A manual order is not a permutation of the frames.
    #[error("invalid frame order: {0}")]
    InvalidOrder(String),
}
