//! Any bytes given to the image decoders must produce an image or an error,
//! never a crash (TIFF, JPEG, PNG, WebP and DNG are detected by content).
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = stackwerk_io::decode(data);
});
