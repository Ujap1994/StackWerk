//! Decodes self-made, synthetic DNG files (Bayer RGGB, uncompressed, 16 bit).

// The test files are tiny: sizes always fit 32 bits.
#![allow(clippy::cast_possible_truncation)]

use stackwerk_libraw::{Demosaic, RawOptions, decode, libraw_version};

/// One TIFF directory entry: tag, type, count, value bytes.
struct Entry(u16, u16, u32, Vec<u8>);

fn shorts(tag: u16, values: &[u16]) -> Entry {
    Entry(
        tag,
        3,
        values.len() as u32,
        values.iter().flat_map(|v| v.to_le_bytes()).collect(),
    )
}

fn longs(tag: u16, values: &[u32]) -> Entry {
    Entry(
        tag,
        4,
        values.len() as u32,
        values.iter().flat_map(|v| v.to_le_bytes()).collect(),
    )
}

fn bytes(tag: u16, values: &[u8]) -> Entry {
    Entry(tag, 1, values.len() as u32, values.to_vec())
}

fn ascii(tag: u16, text: &str) -> Entry {
    let mut data = text.as_bytes().to_vec();
    data.push(0);
    Entry(tag, 2, data.len() as u32, data)
}

fn srationals(tag: u16, values: &[(i32, i32)]) -> Entry {
    let data = values
        .iter()
        .flat_map(|(n, d)| [n.to_le_bytes(), d.to_le_bytes()].concat())
        .collect();
    Entry(tag, 10, values.len() as u32, data)
}

fn rationals(tag: u16, values: &[(u32, u32)]) -> Entry {
    let data = values
        .iter()
        .flat_map(|(n, d)| [n.to_le_bytes(), d.to_le_bytes()].concat())
        .collect();
    Entry(tag, 5, values.len() as u32, data)
}

/// A minimal DNG with an RGGB mosaic of `width × height` 16-bit samples
/// produced by `sample(x, y)`.
fn synthetic_dng(width: u32, height: u32, sample: impl Fn(u32, u32) -> u16) -> Vec<u8> {
    dng_with(width, height, 32803, sample)
}

/// A DNG with the given photometric interpretation (32803 CFA, 34892 linear raw).
fn dng_with(
    width: u32,
    height: u32,
    photometric: u16,
    sample: impl Fn(u32, u32) -> u16,
) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&sample(x, y).to_le_bytes());
        }
    }
    let mut out = b"II*\0\0\0\0\0".to_vec();
    let strip = out.len() as u32;
    out.extend_from_slice(&pixels);
    // sRGB D65 XYZ → camera matrix (the inverse of the sRGB primaries), × 10000.
    let matrix = [
        (32406, 10000),
        (-15372, 10000),
        (-4986, 10000),
        (-9689, 10000),
        (18758, 10000),
        (415, 10000),
        (557, 10000),
        (-2040, 10000),
        (10570, 10000),
    ];
    let mut entries = vec![
        longs(254, &[0]),
        longs(256, &[width]),
        longs(257, &[height]),
        shorts(258, &[16]),
        shorts(259, &[1]),
        shorts(262, &[photometric]),
        ascii(271, "StackWerk"),
        ascii(272, "Synthetic Sensor"),
        longs(273, &[strip]),
        shorts(274, &[1]),
        shorts(277, &[1]),
        longs(278, &[height]),
        longs(279, &[pixels.len() as u32]),
        shorts(284, &[1]),
        shorts(33421, &[2, 2]),
        bytes(33422, &[0, 1, 1, 2]),
        bytes(50706, &[1, 4, 0, 0]),
        bytes(50707, &[1, 1, 0, 0]),
        ascii(50708, "StackWerk Synthetic Sensor"),
        longs(50717, &[65535]),
        srationals(50721, &matrix),
        rationals(50728, &[(1, 1), (1, 1), (1, 1)]),
        shorts(50778, &[21]),
    ];
    entries.sort_by_key(|entry| entry.0);
    let mut values = Vec::new();
    for entry in &entries {
        if entry.3.len() > 4 {
            values.push(out.len() as u32);
            out.extend_from_slice(&entry.3);
            if out.len() % 2 == 1 {
                out.push(0);
            }
        } else {
            let mut inline = entry.3.clone();
            inline.resize(4, 0);
            values.push(u32::from_le_bytes([
                inline[0], inline[1], inline[2], inline[3],
            ]));
        }
    }
    let ifd = out.len() as u32;
    out[4..8].copy_from_slice(&ifd.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (entry, value) in entries.iter().zip(values) {
        out.extend_from_slice(&entry.0.to_le_bytes());
        out.extend_from_slice(&entry.1.to_le_bytes());
        out.extend_from_slice(&entry.2.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

fn mean(values: impl Iterator<Item = u16>) -> f64 {
    let (sum, count) = values.fold((0.0, 0.0), |(s, c), v| (s + f64::from(v), c + 1.0));
    sum / count
}

#[test]
fn decodes_a_neutral_gray_dng() {
    let dng = synthetic_dng(64, 48, |_, _| 16_384);
    let image = decode(&dng, RawOptions::default()).unwrap();
    assert_eq!((image.width, image.height), (64, 48));
    assert_eq!(image.data.len(), 64 * 48 * 3);
    assert_eq!(image.metadata.make, "StackWerk");
    let channel = |c: usize| mean(image.data.iter().skip(c).step_by(3).copied());
    let (r, g, b) = (channel(0), channel(1), channel(2));
    // Neutral input stays neutral and linear (about a quarter of full scale).
    assert!(
        (r - g).abs() / g < 0.02 && (b - g).abs() / g < 0.02,
        "{r} {g} {b}"
    );
    assert!((10_000.0..24_000.0).contains(&g), "{g}");
}

#[test]
fn keeps_linearity() {
    let dark = decode(&synthetic_dng(32, 32, |_, _| 8_000), RawOptions::default()).unwrap();
    let bright = decode(&synthetic_dng(32, 32, |_, _| 16_000), RawOptions::default()).unwrap();
    let ratio = mean(bright.data.iter().copied()) / mean(dark.data.iter().copied());
    assert!((ratio - 2.0).abs() < 0.03, "{ratio}");
}

#[test]
fn offers_every_demosaic_method_and_half_size() {
    let dng = synthetic_dng(32, 32, |x, y| {
        if (x / 4 + y / 4) % 2 == 0 {
            4_000
        } else {
            30_000
        }
    });
    for demosaic in [
        Demosaic::Linear,
        Demosaic::Vng,
        Demosaic::Ppg,
        Demosaic::Ahd,
        Demosaic::Dcb,
        Demosaic::Dht,
        Demosaic::Aahd,
    ] {
        let image = decode(
            &dng,
            RawOptions {
                demosaic,
                half_size: false,
            },
        )
        .unwrap();
        assert_eq!((image.width, image.height), (32, 32), "{demosaic:?}");
    }
    let half = decode(
        &dng,
        RawOptions {
            demosaic: Demosaic::Ahd,
            half_size: true,
        },
    )
    .unwrap();
    assert_eq!((half.width, half.height), (16, 16));
}

#[test]
fn rejects_monochrome_output() {
    // A one-channel linear DNG gives one color, which StackWerk does not accept here.
    let error = decode(
        &dng_with(32, 32, 34892, |_, _| 9_000),
        RawOptions::default(),
    )
    .unwrap_err();
    assert_eq!(error.code, -1);
    assert!(
        error.message.starts_with("unexpected output"),
        "{}",
        error.message
    );
}

#[test]
fn reports_errors() {
    let error = decode(b"definitely not a raw file", RawOptions::default()).unwrap_err();
    assert!(error.code != 0);
    assert_ne!(error.message, "");
    assert!(error.to_string().contains("LibRaw error"));
}

#[test]
fn knows_its_version() {
    assert!(libraw_version().starts_with("0.22"), "{}", libraw_version());
}
