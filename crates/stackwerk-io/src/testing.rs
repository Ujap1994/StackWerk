//! Builders for small, self-made test files of every format.

use std::io::Cursor;

/// One TIFF directory entry.
pub(crate) struct TiffEntry {
    tag: u16,
    kind: u16,
    count: u32,
    bytes: Vec<u8>,
}

impl TiffEntry {
    pub(crate) fn short(tag: u16, values: &[u16]) -> Self {
        Self {
            tag,
            kind: 3,
            count: values.len() as u32,
            bytes: values.iter().flat_map(|v| v.to_le_bytes()).collect(),
        }
    }

    pub(crate) fn long(tag: u16, values: &[u32]) -> Self {
        Self {
            tag,
            kind: 4,
            count: values.len() as u32,
            bytes: values.iter().flat_map(|v| v.to_le_bytes()).collect(),
        }
    }

    pub(crate) fn undefined(tag: u16, values: &[u8]) -> Self {
        Self {
            tag,
            kind: 7,
            count: values.len() as u32,
            bytes: values.to_vec(),
        }
    }

    pub(crate) fn bytes(tag: u16, values: &[u8]) -> Self {
        Self {
            tag,
            kind: 1,
            count: values.len() as u32,
            bytes: values.to_vec(),
        }
    }

    pub(crate) fn rational(tag: u16, values: &[(u32, u32)]) -> Self {
        Self {
            tag,
            kind: 5,
            count: values.len() as u32,
            bytes: values
                .iter()
                .flat_map(|(n, d)| [n.to_le_bytes(), d.to_le_bytes()].concat())
                .collect(),
        }
    }

    pub(crate) fn srational(tag: u16, values: &[(i32, i32)]) -> Self {
        Self {
            tag,
            kind: 10,
            count: values.len() as u32,
            bytes: values
                .iter()
                .flat_map(|(n, d)| [n.to_le_bytes(), d.to_le_bytes()].concat())
                .collect(),
        }
    }

    pub(crate) fn ascii(tag: u16, text: &str) -> Self {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        Self {
            tag,
            kind: 2,
            count: bytes.len() as u32,
            bytes,
        }
    }
}

/// A little-endian TIFF structure: `blobs` are stored first (their offsets
/// are passed to `entries`), then out-of-line values and one IFD.
pub(crate) fn tiff_file(
    blobs: &[Vec<u8>],
    entries: impl FnOnce(&[u32]) -> Vec<TiffEntry>,
) -> Vec<u8> {
    let mut out = b"II*\0\0\0\0\0".to_vec();
    let mut offsets = Vec::new();
    for blob in blobs {
        offsets.push(out.len() as u32);
        out.extend_from_slice(blob);
        if out.len() % 2 == 1 {
            out.push(0);
        }
    }
    let mut entries = entries(&offsets);
    entries.sort_by_key(|entry| entry.tag);
    let mut values = Vec::new();
    for entry in &entries {
        if entry.bytes.len() > 4 {
            values.push(out.len() as u32);
            out.extend_from_slice(&entry.bytes);
            if out.len() % 2 == 1 {
                out.push(0);
            }
        } else {
            let mut inline = entry.bytes.clone();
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
        out.extend_from_slice(&entry.tag.to_le_bytes());
        out.extend_from_slice(&entry.kind.to_le_bytes());
        out.extend_from_slice(&entry.count.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

/// An uncompressed, single-strip TIFF image. `extra` entries replace the
/// defaults with the same tag.
pub(crate) fn tiff_raw(
    width: u32,
    height: u32,
    bits: &[u16],
    sample_format: &[u16],
    photometric: u16,
    data: &[u8],
    extra: &[TiffEntry],
) -> Vec<u8> {
    let samples = bits.len() as u16;
    tiff_file(&[data.to_vec()], |offsets| {
        let mut entries = vec![
            TiffEntry::long(256, &[width]),
            TiffEntry::long(257, &[height]),
            TiffEntry::short(258, bits),
            TiffEntry::short(259, &[1]),
            TiffEntry::short(262, &[photometric]),
            TiffEntry::long(273, &[offsets[0]]),
            TiffEntry::short(277, &[samples]),
            TiffEntry::long(278, &[height]),
            TiffEntry::long(279, &[data.len() as u32]),
            TiffEntry::short(339, sample_format),
        ];
        for entry in extra {
            entries.retain(|existing| existing.tag != entry.tag);
            entries.push(TiffEntry {
                tag: entry.tag,
                kind: entry.kind,
                count: entry.count,
                bytes: entry.bytes.clone(),
            });
        }
        entries
    })
}

/// An 8-bit gray TIFF in `tile × tile` tiles; pixel value `(x + width·y) % 256`.
pub(crate) fn tiled_tiff(width: u32, height: u32, tile: u32) -> Vec<u8> {
    let across = width.div_ceil(tile);
    let down = height.div_ceil(tile);
    let mut blobs = Vec::new();
    for ty in 0..down {
        for tx in 0..across {
            let mut data = Vec::new();
            for y in ty * tile..(ty + 1) * tile {
                for x in tx * tile..(tx + 1) * tile {
                    let inside = x < width && y < height;
                    data.push(if inside {
                        ((x + width * y) % 256) as u8
                    } else {
                        0
                    });
                }
            }
            blobs.push(data);
        }
    }
    let sizes: Vec<u32> = blobs.iter().map(|b| b.len() as u32).collect();
    tiff_file(&blobs, |offsets| {
        vec![
            TiffEntry::long(256, &[width]),
            TiffEntry::long(257, &[height]),
            TiffEntry::short(258, &[8]),
            TiffEntry::short(259, &[1]),
            TiffEntry::short(262, &[1]),
            TiffEntry::short(277, &[1]),
            TiffEntry::long(322, &[tile]),
            TiffEntry::long(323, &[tile]),
            TiffEntry::long(324, offsets),
            TiffEntry::long(325, &sizes),
        ]
    })
}

/// A minimal DNG: RGGB mosaic of 16-bit samples from `sample(x, y)`, neutral
/// white balance, sRGB-based color matrix.
pub(crate) fn synthetic_dng(width: u32, height: u32, sample: impl Fn(u32, u32) -> u16) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&sample(x, y).to_le_bytes());
        }
    }
    let size = pixels.len() as u32;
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
    tiff_file(&[pixels], |offsets| {
        vec![
            TiffEntry::long(254, &[0]),
            TiffEntry::long(256, &[width]),
            TiffEntry::long(257, &[height]),
            TiffEntry::short(258, &[16]),
            TiffEntry::short(259, &[1]),
            TiffEntry::short(262, &[32803]),
            TiffEntry::ascii(271, "StackWerk"),
            TiffEntry::ascii(272, "Synthetic Sensor"),
            TiffEntry::long(273, offsets),
            TiffEntry::short(277, &[1]),
            TiffEntry::long(278, &[height]),
            TiffEntry::long(279, &[size]),
            TiffEntry::short(284, &[1]),
            TiffEntry::short(33421, &[2, 2]),
            TiffEntry::bytes(33422, &[0, 1, 1, 2]),
            TiffEntry::bytes(50706, &[1, 4, 0, 0]),
            TiffEntry::bytes(50707, &[1, 1, 0, 0]),
            TiffEntry::ascii(50708, "StackWerk Synthetic Sensor"),
            TiffEntry::long(50717, &[65535]),
            TiffEntry::srational(50721, &matrix),
            TiffEntry::rational(50728, &[(1, 1), (1, 1), (1, 1)]),
            TiffEntry::short(50778, &[21]),
        ]
    })
}

/// Raw EXIF data (TIFF structure) with an orientation entry.
pub(crate) fn exif_with_orientation(orientation: u16) -> Vec<u8> {
    tiff_file(&[], |_| vec![TiffEntry::short(0x0112, &[orientation])])
}

/// Raw EXIF data without an orientation.
pub(crate) fn exif_without_orientation() -> Vec<u8> {
    tiff_file(&[], |_| vec![TiffEntry::ascii(0x010F, "Maker")])
}

/// Raw EXIF data whose orientation does not fit 16 bits.
pub(crate) fn exif_with_long_orientation(value: u32) -> Vec<u8> {
    tiff_file(&[], |_| vec![TiffEntry::long(0x0112, &[value])])
}

/// A PNG file from raw scanline data.
pub(crate) fn png_bytes(
    width: u32,
    height: u32,
    color: png::ColorType,
    depth: png::BitDepth,
    data: &[u8],
    palette: Option<&[u8]>,
    exif: Option<&[u8]>,
) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(depth);
        if let Some(palette) = palette {
            encoder.set_palette(palette.to_vec());
        }
        let mut writer = encoder.write_header().unwrap();
        if let Some(exif) = exif {
            writer
                .write_chunk(png::chunk::ChunkType(*b"eXIf"), exif)
                .unwrap();
        }
        writer.write_image_data(data).unwrap();
    }
    out
}

/// An 8-bit RGB PNG file.
pub(crate) fn png_rgb8(width: u32, height: u32, data: &[u8], exif: Option<&[u8]>) -> Vec<u8> {
    png_bytes(
        width,
        height,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        data,
        None,
        exif,
    )
}

/// A uniformly colored JPEG file.
pub(crate) fn jpeg_rgb8(width: u32, height: u32, color: [u8; 3]) -> Vec<u8> {
    let data: Vec<u8> = (0..width * height).flat_map(|_| color).collect();
    let mut out = Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 95)
        .encode(&data, width, height, image::ExtendedColorType::Rgb8)
        .unwrap();
    out.into_inner()
}

/// Inserts an `APPn` segment right after the JPEG start marker.
pub(crate) fn with_app_segment(jpeg: &[u8], marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&[0xFF, marker]);
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(payload);
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// A lossless WebP file.
pub(crate) fn webp_lossless(
    width: u32,
    height: u32,
    data: &[u8],
    alpha: bool,
    icc: Option<Vec<u8>>,
    exif: Option<Vec<u8>>,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = image_webp::WebPEncoder::new(&mut out);
    if let Some(icc) = icc {
        encoder.set_icc_profile(icc);
    }
    if let Some(exif) = exif {
        encoder.set_exif_metadata(exif);
    }
    let color = if alpha {
        image_webp::ColorType::Rgba8
    } else {
        image_webp::ColorType::Rgb8
    };
    encoder.encode(data, width, height, color).unwrap();
    out
}

fn chunk(name: [u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = name.to_vec();
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() % 2 == 1 {
        out.push(0);
    }
    out
}

/// A two-frame animated WebP file (frames taken from a lossless 1 × 1 image).
pub(crate) fn webp_animated() -> Vec<u8> {
    let still = webp_lossless(1, 1, &[1, 2, 3], false, None, None);
    // The still image is RIFF/WEBP followed by one VP8L chunk.
    let vp8l = &still[12..];
    let mut frame = vec![0, 0, 0, 0, 0, 0]; // x, y offset
    frame.extend_from_slice(&[0, 0, 0, 0, 0, 0]); // width - 1, height - 1
    frame.extend_from_slice(&[100, 0, 0, 0]); // duration, flags
    frame.extend_from_slice(vp8l);
    let mut body = b"WEBP".to_vec();
    body.extend(chunk(*b"VP8X", &[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
    body.extend(chunk(*b"ANIM", &[0, 0, 0, 0, 0, 0]));
    body.extend(chunk(*b"ANMF", &frame));
    body.extend(chunk(*b"ANMF", &frame));
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_odd_values_to_word_boundaries() {
        assert_eq!(chunk(*b"ABCD", &[1]).len(), 10);
        let file = tiff_file(&[vec![1, 2, 3]], |offsets| {
            vec![
                TiffEntry::undefined(700, &[1, 2, 3, 4, 5]),
                TiffEntry::long(273, offsets),
            ]
        });
        assert_eq!(file.len() % 2, 0);
    }
}
