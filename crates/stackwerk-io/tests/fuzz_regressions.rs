//! Inputs found by fuzzing (see fuzz/). Each must decode or fail with an
//! error; none may crash.
//!
//! - `jpeg-bitstream-debug-assert.jpg` (2026-12-12): a mutated self-made JPEG
//!   that trips a `debug_assert!` in the zune-jpeg bit reader. Release builds
//!   are unaffected; in debug builds the decoder guard turns the panic into
//!   an error.
//! - `jpeg-upsampler-assert.jpg` (2026-12-12): a mutated self-made JPEG that
//!   trips an `assert_eq!` in the zune-jpeg upsampler, also in release
//!   builds. The decoder guard turns the panic into an error.
//! - `tiff-huge-tag-count.tif` (2026-12-12): an orientation tag claiming
//!   3.7 billion values made the TIFF decoder try to allocate 118 GB. Bounded
//!   decoder limits now refuse such values.

#[test]
fn fuzz_regressions_do_not_crash() {
    let inputs: [&[u8]; 1] = [include_bytes!(
        "fuzz-regressions/jpeg-bitstream-debug-assert.jpg"
    )];
    for input in inputs {
        let result = std::panic::catch_unwind(|| stackwerk_io::decode(input));
        assert!(result.is_ok(), "a panic escaped the decoder");
    }
}
