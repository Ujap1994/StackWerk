//! StackWerk's own wrapper around [LibRaw](https://www.libraw.org/), used
//! under the CDDL-1.0.
//!
//! RAW files are decoded *neutrally*: camera white balance, the camera's
//! color matrix, no automatic brightness, no tone curve, 16-bit linear output
//! in the wide-gamut linear Rec. 2020 color space. StackWerk is not a RAW
//! editor; every creative decision stays with the user's own photo editor.

// FFI to the C++ shim in `shim/shim.cpp` needs `unsafe` blocks.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int};

use thiserror::Error;

#[repr(C)]
struct ProcessedImage {
    kind: c_int,
    height: u16,
    width: u16,
    colors: u16,
    bits: u16,
    data_size: u32,
    data: [u8; 1],
}

#[repr(C)]
struct Options {
    quality: c_int,
    half_size: c_int,
    output_color: c_int,
}

#[repr(C)]
struct DecodeResult {
    status: c_int,
    message: [c_char; 256],
    image: *mut ProcessedImage,
    make: [c_char; 64],
    model: [c_char; 64],
    lens: [c_char; 128],
    iso: f32,
    shutter: f32,
    aperture: f32,
    focal_length: f32,
    timestamp: i64,
}

unsafe extern "C" {
    fn sw_raw_decode(
        buffer: *const u8,
        size: usize,
        options: *const Options,
        result: *mut DecodeResult,
    );
    fn sw_raw_free(result: *mut DecodeResult);
    fn sw_raw_version() -> *const c_char;
}

/// LibRaw's output color space "Rec. 2020" (linear, because gamma is 1.0).
const OUTPUT_REC2020: c_int = 8;

/// Demosaicing methods offered by LibRaw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Demosaic {
    /// Bilinear interpolation (fastest, softest).
    Linear,
    /// Variable Number of Gradients.
    Vng,
    /// Patterned Pixel Grouping.
    Ppg,
    /// Adaptive Homogeneity-Directed (the default: sharp and robust).
    #[default]
    Ahd,
    /// DCB.
    Dcb,
    /// DHT.
    Dht,
    /// Modified AHD.
    Aahd,
}

impl Demosaic {
    fn code(self) -> c_int {
        match self {
            Self::Linear => 0,
            Self::Vng => 1,
            Self::Ppg => 2,
            Self::Ahd => 3,
            Self::Dcb => 4,
            Self::Dht => 11,
            Self::Aahd => 12,
        }
    }
}

/// Decoding options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RawOptions {
    /// Demosaicing method.
    pub demosaic: Demosaic,
    /// Half-size output (2 × 2 pixel blocks, no demosaicing): fast previews.
    pub half_size: bool,
}

/// Camera and exposure facts LibRaw reports.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RawMetadata {
    /// Camera manufacturer.
    pub make: String,
    /// Camera model.
    pub model: String,
    /// Lens name, if known.
    pub lens: String,
    /// ISO speed.
    pub iso: f32,
    /// Exposure time in seconds.
    pub shutter: f32,
    /// F-number.
    pub aperture: f32,
    /// Focal length in millimeters.
    pub focal_length: f32,
    /// Capture time as a Unix timestamp (0 if unknown).
    pub timestamp: i64,
}

/// A decoded RAW image: linear Rec. 2020, 16-bit, RGB interleaved, upright.
#[derive(Debug, Clone, PartialEq)]
pub struct RawImage {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// `width × height × 3` samples, `RGBRGB…`.
    pub data: Vec<u16>,
    /// Camera and exposure facts.
    pub metadata: RawMetadata,
}

/// LibRaw could not decode the data.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message} (LibRaw error {code})")]
pub struct RawError {
    /// LibRaw's error code.
    pub code: i32,
    /// LibRaw's error text.
    pub message: String,
}

fn text(chars: &[c_char]) -> String {
    let bytes: Vec<u8> = chars
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c.to_ne_bytes()[0]) // c_char is i8 or u8 depending on the target
        .collect();
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

/// Frees LibRaw's image when dropped.
struct Guard(DecodeResult);

impl Drop for Guard {
    fn drop(&mut self) {
        // SAFETY: the result was filled by `sw_raw_decode`; freeing twice is
        // prevented by the shim, which clears the pointer.
        unsafe { sw_raw_free(&raw mut self.0) };
    }
}

/// Decodes a RAW (or DNG) file from memory.
///
/// # Errors
///
/// [`RawError`] if LibRaw cannot open, unpack or process the data, or
/// returns an image that is not 16-bit RGB.
pub fn decode(bytes: &[u8], options: RawOptions) -> Result<RawImage, RawError> {
    let options = Options {
        quality: options.demosaic.code(),
        half_size: c_int::from(options.half_size),
        output_color: OUTPUT_REC2020,
    };
    // SAFETY: an all-zero `DecodeResult` is valid (null pointer, zero numbers).
    let mut guard = Guard(unsafe { std::mem::zeroed() });
    // SAFETY: `bytes` is valid for its length; the shim only reads it and
    // writes the result structure.
    unsafe {
        sw_raw_decode(
            bytes.as_ptr(),
            bytes.len(),
            &raw const options,
            &raw mut guard.0,
        );
    }
    let result = &guard.0;
    if result.status != 0 {
        return Err(RawError {
            code: result.status,
            message: text(&result.message),
        });
    }
    // SAFETY: on success the shim returns a valid processed image.
    let image = unsafe { &*result.image };
    let (width, height) = (usize::from(image.width), usize::from(image.height));
    if (image.bits, image.colors) != (16, 3) {
        return Err(RawError {
            code: -1,
            message: format!(
                "unexpected output: {} colors, {} bits",
                image.colors, image.bits
            ),
        });
    }
    // SAFETY: LibRaw stores `data_size` bytes right after the header fields.
    let bytes =
        unsafe { std::slice::from_raw_parts(image.data.as_ptr(), image.data_size as usize) };
    let data = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_ne_bytes(*pair))
        .take(width * height * 3)
        .collect();
    Ok(RawImage {
        width,
        height,
        data,
        metadata: RawMetadata {
            make: text(&result.make),
            model: text(&result.model),
            lens: text(&result.lens),
            iso: result.iso,
            shutter: result.shutter,
            aperture: result.aperture,
            focal_length: result.focal_length,
            timestamp: result.timestamp,
        },
    })
}

/// The version of the bundled LibRaw.
#[must_use]
pub fn libraw_version() -> String {
    // SAFETY: LibRaw returns a static, NUL-terminated string.
    unsafe { CStr::from_ptr(sw_raw_version()) }
        .to_string_lossy()
        .into_owned()
}
