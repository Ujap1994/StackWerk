//! Core of the StackWerk focus-stacking engine.
//!
//! The desktop app, the command-line tool and the tests all talk to the engine
//! through [`Engine::dispatch`]: a JSON request goes in, a JSON reply comes
//! out. Keeping the boundary this narrow makes the engine easy to run in a
//! separate, crash-isolated process.

mod engine;
mod info;

pub use engine::{Engine, ErrorCode, METHODS};
pub use info::EngineInfo;

/// The engine version (the version of the Rust workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The name the engine reports about itself.
pub const NAME: &str = "StackWerk Engine";
