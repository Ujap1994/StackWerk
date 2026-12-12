//! Node-API addon for the StackWerk desktop app.
//!
//! The desktop app loads this library inside an Electron utility process, so a
//! crash in native code never takes the user interface down with it. The
//! engine lives as long as that process. This crate is a thin bridge: all
//! logic lives in `stackwerk-core`, where it is unit-tested.

// The `#[napi]` macro generates the FFI glue, which needs `unsafe` blocks.
#![allow(unsafe_code)]

use std::sync::{LazyLock, Mutex, PoisonError};

use napi_derive::napi;
use stackwerk_core::Engine;

static ENGINE: LazyLock<Mutex<Engine>> = LazyLock::new(|| Mutex::new(Engine::new()));

/// Executes one engine request (`{"method": ..., "params": ...}`) and returns
/// the JSON reply.
#[napi]
#[must_use]
#[allow(clippy::needless_pass_by_value)] // Node-API hands over an owned string.
pub fn dispatch(request: String) -> String {
    ENGINE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .dispatch(&request)
}

/// Returns the engine version.
#[napi]
#[must_use]
pub fn engine_version() -> String {
    stackwerk_core::VERSION.to_owned()
}
