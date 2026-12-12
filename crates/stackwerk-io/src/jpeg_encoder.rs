//! Baseline JPEG encoder, written for StackWerk from ITU-T Recommendation
//! T.81 (ISO/IEC 10918-1): sequential DCT, 8-bit samples, Huffman coding with
//! the example tables of Annex K, YCbCr per JFIF 1.02 (ITU-T T.871).

// Block and table indices are tiny; converting them to f32 is exact.
#![allow(clippy::cast_precision_loss)]

/// Chroma subsampling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Subsampling {
    /// Full color resolution (best quality).
    #[default]
    Full,
    /// Half horizontal color resolution (4:2:2).
    Half,
    /// Half horizontal and vertical color resolution (4:2:0, smallest files).
    Quarter,
}

impl Subsampling {
    /// Luma sampling factors (horizontal, vertical).
    fn factors(self) -> (usize, usize) {
        match self {
            Self::Full => (1, 1),
            Self::Half => (2, 1),
            Self::Quarter => (2, 2),
        }
    }
}

/// Zigzag order: position `i` of the coded sequence → index in the 8 × 8 block.
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// Example quantization tables of T.81 Annex K.1 (natural order).
const LUMA_QUANT: [u16; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];
const CHROMA_QUANT: [u16; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];

/// Example Huffman tables of T.81 Annex K.3: code counts per length 1–16, values.
const DC_LUMA: ([u8; 16], &[u8]) = (
    [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
);
const DC_CHROMA: ([u8; 16], &[u8]) = (
    [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
);
const AC_LUMA: ([u8; 16], &[u8]) = (
    [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
    &[
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
        0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52,
        0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25,
        0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45,
        0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83,
        0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
        0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6,
        0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3,
        0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8,
        0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
);
const AC_CHROMA: ([u8; 16], &[u8]) = (
    [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
    &[
        0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61,
        0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33,
        0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18,
        0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44,
        0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63,
        0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a,
        0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97,
        0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4,
        0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca,
        0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7,
        0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
);

/// Scales a base quantization table to `quality` (1–100, 50 = Annex K).
fn quant_table(base: &[u16; 64], quality: u8) -> [u16; 64] {
    let quality = u32::from(quality.clamp(1, 100));
    let scale = if quality < 50 {
        5000 / quality
    } else {
        200 - 2 * quality
    };
    base.map(|value| {
        let scaled = (u32::from(value) * scale + 50) / 100;
        u16::try_from(scaled.clamp(1, 255)).expect("clamped to 255")
    })
}

/// A Huffman code table: (code, length) for each symbol (T.81 Annex C).
struct Huffman {
    codes: [(u16, u8); 256],
}

impl Huffman {
    fn new((counts, values): ([u8; 16], &[u8])) -> Self {
        let mut codes = [(0, 0); 256];
        let mut code: u16 = 0;
        let mut k = 0;
        for (length, &count) in (1..=16u8).zip(&counts) {
            for _ in 0..count {
                codes[usize::from(values[k])] = (code, length);
                code += 1;
                k += 1;
            }
            code <<= 1;
        }
        Self { codes }
    }
}

/// Writes bits MSB first with JPEG byte stuffing.
#[derive(Default)]
struct BitWriter {
    out: Vec<u8>,
    buffer: u32,
    bits: u8,
}

impl BitWriter {
    fn put(&mut self, value: u16, length: u8) {
        self.buffer = (self.buffer << length) | u32::from(value);
        self.bits += length;
        while self.bits >= 8 {
            self.bits -= 8;
            let byte = (self.buffer >> self.bits) as u8;
            self.out.push(byte);
            if byte == 0xFF {
                self.out.push(0);
            }
        }
        self.buffer &= (1 << self.bits) - 1;
    }

    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            // Pad with one bits.
            self.put((1 << (8 - self.bits)) - 1, 8 - self.bits);
        }
        self.out
    }
}

/// The size category of a coefficient and its value bits (T.81 F.1.2.1).
fn category(value: i32) -> (u8, u16) {
    let magnitude = value.unsigned_abs();
    let size = magnitude.bit_width() as u8;
    let bits = if value < 0 { value - 1 } else { value };
    (size, (bits.cast_unsigned() & ((1 << size) - 1)) as u16)
}

/// The forward DCT basis: `C(u)/2 · cos((2x + 1) u π / 16)`.
fn dct_basis() -> [[f32; 8]; 8] {
    let mut basis = [[0.0; 8]; 8];
    for (u, row) in basis.iter_mut().enumerate() {
        let scale = if u == 0 {
            std::f32::consts::FRAC_1_SQRT_2
        } else {
            1.0
        } / 2.0;
        for (x, value) in row.iter_mut().enumerate() {
            *value = scale * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos();
        }
    }
    basis
}

/// One component plane (full or subsampled) with edge replication.
struct Plane {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

impl Plane {
    fn at(&self, x: usize, y: usize) -> f32 {
        self.values[y.min(self.height - 1) * self.width + x.min(self.width - 1)]
    }

    /// Averages `fx × fy` pixel boxes.
    fn downsample(&self, fx: usize, fy: usize) -> Self {
        let width = self.width.div_ceil(fx);
        let height = self.height.div_ceil(fy);
        let mut values = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut sum = 0.0;
                for dy in 0..fy {
                    for dx in 0..fx {
                        sum += self.at(x * fx + dx, y * fy + dy);
                    }
                }
                values.push(sum / (fx * fy) as f32);
            }
        }
        Self {
            width,
            height,
            values,
        }
    }
}

struct Component<'a> {
    plane: Plane,
    h: usize,
    v: usize,
    quant: [u16; 64],
    dc: &'a Huffman,
    ac: &'a Huffman,
    previous_dc: i32,
}

fn encode_block(
    writer: &mut BitWriter,
    component: &mut Component<'_>,
    origin: (usize, usize),
    basis: &[[f32; 8]; 8],
) {
    let mut block = [[0.0f32; 8]; 8];
    for (y, row) in block.iter_mut().enumerate() {
        for (x, value) in row.iter_mut().enumerate() {
            *value = component.plane.at(origin.0 + x, origin.1 + y) - 128.0;
        }
    }
    // Separable 2-D DCT: rows, then columns.
    let mut temp = [[0.0f32; 8]; 8];
    for y in 0..8 {
        for u in 0..8 {
            temp[y][u] = (0..8).map(|x| basis[u][x] * block[y][x]).sum();
        }
    }
    let mut coefficients = [0i32; 64];
    for v in 0..8 {
        for u in 0..8 {
            let sum: f32 = (0..8).map(|y| basis[v][y] * temp[y][u]).sum();
            let q = f32::from(component.quant[v * 8 + u]);
            coefficients[v * 8 + u] = (sum / q).round() as i32;
        }
    }
    let diff = coefficients[0] - component.previous_dc;
    component.previous_dc = coefficients[0];
    let (size, bits) = category(diff);
    let (code, length) = component.dc.codes[usize::from(size)];
    writer.put(code, length);
    writer.put(bits, size);
    let mut run = 0;
    for &index in &ZIGZAG[1..] {
        let value = coefficients[index];
        if value == 0 {
            run += 1;
            continue;
        }
        while run >= 16 {
            let (code, length) = component.ac.codes[0xF0];
            writer.put(code, length);
            run -= 16;
        }
        let (size, bits) = category(value);
        let (code, length) = component.ac.codes[(run << 4) | usize::from(size)];
        writer.put(code, length);
        writer.put(bits, size);
        run = 0;
    }
    if run > 0 {
        let (code, length) = component.ac.codes[0x00];
        writer.put(code, length);
    }
}

fn segment(out: &mut Vec<u8>, marker: u8, payload: &[u8]) {
    out.extend_from_slice(&[0xFF, marker]);
    let length = u16::try_from(payload.len() + 2).expect("segments are shorter than 64 KiB");
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(payload);
}

fn huffman_segment(out: &mut Vec<u8>, class_id: u8, (counts, values): ([u8; 16], &[u8])) {
    let mut payload = vec![class_id];
    payload.extend_from_slice(&counts);
    payload.extend_from_slice(values);
    segment(out, 0xC4, &payload);
}

/// Markers and tables up to the start of the scan (T.81 B.2).
fn headers(
    (width, height): (u16, u16),
    components: &[Component<'_>],
    app_segments: &[AppSegment],
) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    segment(&mut out, 0xE0, b"JFIF\0\x01\x02\0\0\x01\0\x01\0\0");
    for (marker, payload) in app_segments {
        segment(&mut out, *marker, payload);
    }
    for (id, component) in components.iter().enumerate().take(2) {
        let mut payload = vec![id as u8];
        payload.extend(ZIGZAG.iter().map(|&i| component.quant[i] as u8));
        segment(&mut out, 0xDB, &payload);
    }
    let mut frame = vec![8];
    frame.extend_from_slice(&height.to_be_bytes());
    frame.extend_from_slice(&width.to_be_bytes());
    frame.push(components.len() as u8);
    for (i, component) in components.iter().enumerate() {
        frame.extend_from_slice(&[
            i as u8 + 1,
            ((component.h as u8) << 4) | component.v as u8,
            u8::from(i > 0),
        ]);
    }
    segment(&mut out, 0xC0, &frame);
    huffman_segment(&mut out, 0x00, DC_LUMA);
    huffman_segment(&mut out, 0x10, AC_LUMA);
    if components.len() == 3 {
        huffman_segment(&mut out, 0x01, DC_CHROMA);
        huffman_segment(&mut out, 0x11, AC_CHROMA);
    }
    let mut scan = vec![components.len() as u8];
    for i in 0..components.len() {
        let tables = if i == 0 { 0x00 } else { 0x11 };
        scan.extend_from_slice(&[i as u8 + 1, tables]);
    }
    scan.extend_from_slice(&[0, 63, 0]);
    segment(&mut out, 0xDA, &scan);
    out
}

/// Application segments to embed: `(marker, payload)`, for example APP1 EXIF.
pub(crate) type AppSegment = (u8, Vec<u8>);

/// Encodes interleaved 8-bit samples (1 = gray, 3 = RGB channels).
///
/// # Panics
///
/// If `channels` is not 1 or 3, the sizes are zero or do not fit 16 bits, or
/// `samples` is too short.
#[must_use]
pub(crate) fn encode(
    (width, height): (usize, usize),
    channels: usize,
    samples: &[u8],
    quality: u8,
    subsampling: Subsampling,
    app_segments: &[AppSegment],
) -> Vec<u8> {
    assert!(channels == 1 || channels == 3, "JPEG needs 1 or 3 channels");
    assert!(
        samples.len() >= width * height * channels,
        "too few samples"
    );
    let (w16, h16) = (
        u16::try_from(width).expect("JPEG width fits 16 bits"),
        u16::try_from(height).expect("JPEG height fits 16 bits"),
    );
    let plane = |convert: &dyn Fn(f32, f32, f32) -> f32| Plane {
        width,
        height,
        values: (0..width * height)
            .map(|i| {
                let p = &samples[i * channels..];
                if channels == 1 {
                    f32::from(p[0])
                } else {
                    convert(f32::from(p[0]), f32::from(p[1]), f32::from(p[2]))
                }
            })
            .collect(),
    };
    let dc_luma = Huffman::new(DC_LUMA);
    let ac_luma = Huffman::new(AC_LUMA);
    let dc_chroma = Huffman::new(DC_CHROMA);
    let ac_chroma = Huffman::new(AC_CHROMA);
    let luma_quant = quant_table(&LUMA_QUANT, quality);
    let chroma_quant = quant_table(&CHROMA_QUANT, quality);
    let (hmax, vmax) = if channels == 1 {
        (1, 1)
    } else {
        subsampling.factors()
    };
    let mut components = vec![Component {
        plane: plane(&|r, g, b| 0.299 * r + 0.587 * g + 0.114 * b),
        h: hmax,
        v: vmax,
        quant: luma_quant,
        dc: &dc_luma,
        ac: &ac_luma,
        previous_dc: 0,
    }];
    if channels == 3 {
        let cb = plane(&|r, g, b| -0.168_736 * r - 0.331_264 * g + 0.5 * b + 128.0);
        let cr = plane(&|r, g, b| 0.5 * r - 0.418_688 * g - 0.081_312 * b + 128.0);
        for chroma in [cb, cr] {
            components.push(Component {
                plane: chroma.downsample(hmax, vmax),
                h: 1,
                v: 1,
                quant: chroma_quant,
                dc: &dc_chroma,
                ac: &ac_chroma,
                previous_dc: 0,
            });
        }
    }

    let mut out = headers((w16, h16), &components, app_segments);

    let basis = dct_basis();
    let mut writer = BitWriter::default();
    for my in 0..height.div_ceil(8 * vmax) {
        for mx in 0..width.div_ceil(8 * hmax) {
            for component in &mut components {
                for by in 0..component.v {
                    for bx in 0..component.h {
                        let origin = ((mx * component.h + bx) * 8, (my * component.v + by) * 8);
                        encode_block(&mut writer, component, origin, &basis);
                    }
                }
            }
        }
    }
    out.extend(writer.finish());
    out.extend_from_slice(&[0xFF, 0xD9]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn psnr(a: &[u8], b: &[u8]) -> f64 {
        let mse = a
            .iter()
            .zip(b)
            .map(|(&x, &y)| (f64::from(x) - f64::from(y)).powi(2))
            .sum::<f64>()
            / a.len() as f64;
        10.0 * (255.0f64.powi(2) / mse.max(1e-12)).log10()
    }

    fn pattern(width: usize, height: usize) -> Vec<u8> {
        (0..width * height)
            .flat_map(|i| {
                let (x, y) = ((i % width) as f32, (i / width) as f32);
                [
                    (128.0 + 100.0 * (x / 9.0).sin()) as u8,
                    (128.0 + 90.0 * (y / 7.0).cos()) as u8,
                    ((x + y) * 2.0).min(255.0) as u8,
                ]
            })
            .collect()
    }

    fn decode_rgb(jpeg: &[u8]) -> (usize, usize, Vec<u8>) {
        let mut decoder = zune_jpeg::JpegDecoder::new(jpeg);
        let data = decoder.decode().unwrap();
        let info = decoder.info().unwrap();
        (usize::from(info.width), usize::from(info.height), data)
    }

    #[test]
    fn round_trips_with_every_subsampling() {
        let (width, height) = (37, 23);
        let image = pattern(width, height);
        for (subsampling, minimum) in [
            (Subsampling::Full, 38.0),
            (Subsampling::Half, 33.0),
            (Subsampling::Quarter, 31.0),
        ] {
            let jpeg = encode((width, height), 3, &image, 95, subsampling, &[]);
            let (w, h, decoded) = decode_rgb(&jpeg);
            assert_eq!((w, h), (width, height));
            let quality = psnr(&image, &decoded);
            assert!(quality > minimum, "{subsampling:?}: {quality:.1} dB");
        }
    }

    #[test]
    fn quality_trades_size_for_fidelity() {
        let image = pattern(64, 64);
        let low = encode((64, 64), 3, &image, 10, Subsampling::Full, &[]);
        let high = encode((64, 64), 3, &image, 100, Subsampling::Full, &[]);
        assert!(low.len() < high.len());
        assert!(psnr(&image, &decode_rgb(&low).2) < psnr(&image, &decode_rgb(&high).2));
        assert_eq!(quant_table(&LUMA_QUANT, 50), LUMA_QUANT);
        assert_eq!(quant_table(&LUMA_QUANT, 100), [1; 64]);
        assert_eq!(quant_table(&LUMA_QUANT, 0)[0], 255);
    }

    #[test]
    fn encodes_gray_images() {
        let gray: Vec<u8> = (0..20 * 10).map(|i| (i * 3 % 256) as u8).collect();
        let jpeg = encode((20, 10), 1, &gray, 90, Subsampling::Quarter, &[]);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
            &jpeg,
            zune_core::options::DecoderOptions::default()
                .jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::Luma),
        );
        let output = decoder.decode().unwrap();
        assert!(psnr(&gray, &output) > 30.0);
    }

    #[test]
    fn embeds_application_segments_and_handles_extreme_values() {
        let black_white: Vec<u8> = (0..16 * 16 * 3)
            .map(|i| if i % 6 < 3 { 0 } else { 255 })
            .collect();
        let jpeg = encode(
            (16, 16),
            3,
            &black_white,
            100,
            Subsampling::Full,
            &[(0xE1, b"Exif\0\0abc".to_vec())],
        );
        assert!(jpeg.windows(9).any(|w| w == b"Exif\0\0abc"));
        let (_, _, decoded) = decode_rgb(&jpeg);
        assert!(psnr(&black_white, &decoded) > 20.0);
    }

    #[test]
    fn codes_long_zero_runs() {
        // Only the highest-frequency coefficient is set: 62 zeros come first,
        // which needs the "16 zeros" code three times.
        let basis = dct_basis();
        let block: Vec<u8> = (0..64)
            .map(|i| (128.0 + 400.0 * basis[7][i % 8] * basis[7][i / 8]).round() as u8)
            .collect();
        // Quality 50 (the Annex K tables) quantizes the rounding noise to zero.
        let jpeg = encode((8, 8), 1, &block, 50, Subsampling::Full, &[]);
        let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
            &jpeg,
            zune_core::options::DecoderOptions::default()
                .jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::Luma),
        );
        assert!(psnr(&block, &decoder.decode().unwrap()) > 28.0);
    }

    #[test]
    fn categories_and_bit_writer() {
        assert_eq!(category(0), (0, 0));
        assert_eq!(category(1), (1, 1));
        assert_eq!(category(-1), (1, 0));
        assert_eq!(category(-3), (2, 0));
        assert_eq!(category(255), (8, 255));
        let mut writer = BitWriter::default();
        writer.put(0xFF, 8);
        writer.put(0b1, 1);
        assert_eq!(writer.finish(), [0xFF, 0x00, 0xFF, 0x00]);
    }

    #[test]
    #[should_panic(expected = "JPEG needs 1 or 3 channels")]
    fn rejects_other_channel_counts() {
        let _ = encode((1, 1), 2, &[0, 0], 90, Subsampling::Full, &[]);
    }

    #[test]
    #[should_panic(expected = "too few samples")]
    fn rejects_short_input() {
        let _ = encode((2, 2), 3, &[0; 3], 90, Subsampling::Full, &[]);
    }

    #[test]
    #[should_panic(expected = "JPEG width fits 16 bits")]
    fn rejects_huge_widths() {
        let _ = encode((70_000, 1), 1, &vec![0; 70_000], 90, Subsampling::Full, &[]);
    }

    #[test]
    #[should_panic(expected = "JPEG height fits 16 bits")]
    fn rejects_huge_heights() {
        let _ = encode((1, 70_000), 1, &vec![0; 70_000], 90, Subsampling::Full, &[]);
    }
}
