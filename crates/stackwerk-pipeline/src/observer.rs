//! Progress reports and cancellation.

use crate::{PipelineError, Result};

/// The steps that report progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Reading files and making thumbnails.
    Import,
    /// Measuring sharpness to put the frames in order.
    Order,
    /// Aligning frames.
    Align,
    /// Fusing frames (first pass).
    Fuse,
    /// Composing the result (second pass of the Depth Map method).
    Compose,
}

impl Stage {
    /// A stable name for messages.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Import => "import",
            Self::Order => "order",
            Self::Align => "align",
            Self::Fuse => "fuse",
            Self::Compose => "compose",
        }
    }
}

/// Receives progress and may ask to stop.
pub trait Observer: Sync {
    /// `done` of `total` items of `stage` are finished.
    fn progress(&self, stage: Stage, done: usize, total: usize);

    /// Whether the work should stop as soon as possible.
    fn cancelled(&self) -> bool {
        false
    }
}

/// An observer that ignores progress and never cancels.
#[derive(Debug, Clone, Copy, Default)]
pub struct Silent;

impl Observer for Silent {
    fn progress(&self, _: Stage, _: usize, _: usize) {}
}

/// Fails with [`PipelineError::Cancelled`] if the observer asks to stop.
pub(crate) fn check(observer: &dyn Observer) -> Result<()> {
    if observer.cancelled() {
        Err(PipelineError::Cancelled)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Stop;
    impl Observer for Stop {
        fn progress(&self, _: Stage, _: usize, _: usize) {}
        fn cancelled(&self) -> bool {
            true
        }
    }

    #[test]
    fn names_and_cancellation() {
        let stages = [
            Stage::Import,
            Stage::Order,
            Stage::Align,
            Stage::Fuse,
            Stage::Compose,
        ];
        assert_eq!(
            stages.map(Stage::name),
            ["import", "order", "align", "fuse", "compose"]
        );
        Silent.progress(Stage::Import, 0, 1);
        assert!(check(&Silent).is_ok());
        assert!(matches!(check(&Stop), Err(PipelineError::Cancelled)));
        Stop.progress(Stage::Fuse, 1, 1);
    }
}
