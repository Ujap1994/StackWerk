//! Information about the engine build and the machine it runs on.

use std::num::NonZeroUsize;

use serde::Serialize;

/// What the engine reports for the `engine.info` method.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EngineInfo {
    /// Product name of the engine.
    pub name: &'static str,
    /// Engine version.
    pub version: &'static str,
    /// Operating system the engine was built for (`macos`, `windows`, `linux`).
    pub os: &'static str,
    /// CPU architecture the engine was built for (`aarch64`, `x86_64`).
    pub arch: &'static str,
    /// Number of hardware threads available to the engine.
    pub threads: usize,
    /// `true` for debug builds.
    pub debug: bool,
}

impl EngineInfo {
    /// Information about the running engine.
    #[must_use]
    pub fn current() -> Self {
        Self {
            name: crate::NAME,
            version: crate::VERSION,
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            threads: std::thread::available_parallelism().map_or(1, NonZeroUsize::get),
            debug: cfg!(debug_assertions),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_this_build() {
        let info = EngineInfo::current();
        assert_eq!(info.name, "StackWerk Engine");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.os, std::env::consts::OS);
        assert_eq!(info.arch, std::env::consts::ARCH);
        assert!(info.threads >= 1);
        assert_eq!(info.debug, cfg!(debug_assertions));
    }
}
