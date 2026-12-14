//! StackWerk's processing pipeline, shared by the desktop app and the
//! command-line tool: import with thumbnails, alignment, fusion, previews and
//! export. Every long step reports progress to an [`Observer`] and stops when
//! the observer asks for it. Frames are streamed: each is read, aligned and
//! fused while the next ones are decoded, within a memory budget.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod cache;
pub mod demo;
pub mod export;
pub mod history;
pub mod import;
pub mod jobs;
pub mod load;
pub mod memory;
pub mod observer;
pub mod proxy;
pub mod stack;
pub mod view;

pub use cache::FrameCache;
pub use demo::write_demo_stack;
pub use export::{ExportRequest, export, export_depth, preview};
pub use history::{HISTORY_LIMIT, History};
pub use import::{FrameInfo, expand, import, is_supported};
pub use jobs::{Jobs, base64};
pub use load::load;
pub use memory::DEFAULT_MEMORY_BUDGET;
pub use observer::{Observer, Silent, Stage};
pub use proxy::Proxies;
pub use stack::{StackRequest, StackResult, align, method_name, stack};
pub use view::{Clip, Histogram, ViewOptions, clipping, histogram, view};

/// Why a pipeline step failed.
#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    /// Reading or writing a file failed.
    #[error(transparent)]
    Io(#[from] stackwerk_io::IoError),
    /// Color management failed.
    #[error(transparent)]
    Color(#[from] stackwerk_color::ColorError),
    /// The frames cannot be aligned.
    #[error(transparent)]
    Align(#[from] stackwerk_align::AlignError),
    /// The request cannot be carried out.
    #[error("{0}")]
    Invalid(String),
    /// The observer asked to stop.
    #[error("cancelled")]
    Cancelled,
}

/// Result of a pipeline step.
pub type Result<T> = std::result::Result<T, PipelineError>;
