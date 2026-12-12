//! Inputs found by fuzzing (see fuzz/). Each must decode or fail with an
//! error; none may crash.
//!
//! - `jpeg-bitstream-debug-assert.jpg` (2026-12-12): a mutated self-made JPEG
//!   that trips a `debug_assert!` in the zune-jpeg bit reader. Release builds
//!   are unaffected; in debug builds the decoder guard turns the panic into
//!   an error.

#[test]
fn fuzz_regressions_do_not_crash() {
    let inputs: [&[u8]; 1] = [include_bytes!(
        "fuzz-regressions/jpeg-bitstream-debug-assert.jpg"
    )];
    for input in inputs {
        let _ = stackwerk_io::decode(input);
    }
}
