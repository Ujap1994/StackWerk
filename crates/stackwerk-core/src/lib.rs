//! Core of the StackWerk focus-stacking engine.
//!
//! The desktop app, the command-line tool and the tests all talk to the engine
//! through [`Engine::dispatch`]: a JSON request goes in, a JSON reply comes
//! out. Keeping the boundary this narrow makes the engine easy to run in a
//! separate, crash-isolated process.

// Test data is generated from small integers; exact comparisons are intended.
#![cfg_attr(test, allow(clippy::cast_precision_loss, clippy::float_cmp))]

pub mod budget;
mod engine;
pub mod image;
mod info;
pub mod scratch;
pub mod tile;

pub use budget::{BudgetExceeded, MemoryBudget, Reservation};
pub use engine::{Engine, ErrorCode, METHODS};
pub use image::{Image, ImageError, Rect};
pub use info::EngineInfo;
pub use scratch::{ScratchDir, SpilledImage};

/// The engine version (the version of the Rust workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The name the engine reports about itself.
pub const NAME: &str = "StackWerk Engine";
