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
use stackwerk_pipeline::Jobs;

static ENGINE: LazyLock<Mutex<Engine>> = LazyLock::new(|| Mutex::new(Engine::new()));

/// Long-running jobs (import, render, export); see `stackwerk_pipeline::jobs`.
static JOBS: LazyLock<Jobs> = LazyLock::new(Jobs::new);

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

/// Starts a job for a JSON request `{"method": …, "params": {…}}`.
#[napi]
#[must_use]
#[allow(clippy::needless_pass_by_value)] // Node-API hands over an owned string.
pub fn job_start(request: String) -> u32 {
    JOBS.start(&request)
}

/// The new events of a job as JSON `{"events": […], "done": bool}`.
#[napi]
#[must_use]
pub fn job_poll(id: u32) -> String {
    JOBS.poll(id)
}

/// Asks a job to stop.
#[napi]
#[must_use]
pub fn job_cancel(id: u32) -> bool {
    JOBS.cancel(id)
}
