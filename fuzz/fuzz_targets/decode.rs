//! Any bytes given to the image decoders must produce an image or an error,
//! never a crash (TIFF, JPEG, PNG, WebP and DNG are detected by content).
//!
//! StackWerk turns panics inside third-party decoders into errors. libFuzzer
//! normally reports every panic, even caught ones, so the default panic hook
//! is restored: only a panic that escapes `decode` (or a real crash) counts.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(
    init: {
        let _ = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
    },
    |data: &[u8]| {
        let _ = stackwerk_io::decode(data);
    }
);
