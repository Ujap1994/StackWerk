//! LibRaw behind StackWerk's wrapper, at half size for speed.
#![no_main]

use libfuzzer_sys::fuzz_target;
use stackwerk_libraw::{RawOptions, decode};

fuzz_target!(|data: &[u8]| {
    let options = RawOptions {
        half_size: true,
        ..RawOptions::default()
    };
    let _ = decode(data, options);
});
