//! Views of a result for the viewer: sRGB images of a region, optionally
//! lossless and with clipped pixels marked, and the result's histogram.
//! Clipping and the histogram are measured at full resolution in bands of
//! rows, so they need little memory and catch single clipped pixels.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use rayon::prelude::*;
use stackwerk_align::Plane;
use stackwerk_color::{ColorSpace, OutputProfile, from_working};
use stackwerk_core::{Image, Rect};
use stackwerk_io::{OutputFormat, OutputMetadata, SampleDepth, Subsampling, encode};

use crate::Result;

/// Rows converted at a time.
const BAND: usize = 64;
/// sRGB values at or above this are clipped highlights (8-bit 255).
const WHITE: f32 = 254.5 / 255.0;
/// sRGB values at or below this are clipped shadows (8-bit 0).
const BLACK: f32 = 0.5 / 255.0;

/// How a pixel is clipped in sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Clip {
    /// Within range.
    None = 0,
    /// Every channel at black.
    Shadow = 1,
    /// A channel at white.
    Highlight = 2,
}

/// How a view is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewOptions {
    /// The longer side at most, in pixels.
    pub max_size: usize,
    /// PNG instead of JPEG (pixel-accurate, larger).
    pub lossless: bool,
    /// Clipped highlights in red, clipped shadows in blue.
    pub clipping: bool,
}

fn classify(mut pixel: impl Iterator<Item = f32> + Clone) -> Clip {
    if pixel.clone().any(|v| v >= WHITE) {
        Clip::Highlight
    } else if pixel.all(|v| v <= BLACK) {
        Clip::Shadow
    } else {
        Clip::None
    }
}

/// The bands of rows of an image of height `h`.
fn bands(width: usize, height: usize) -> impl IndexedParallelIterator<Item = Rect> {
    (0..height.div_ceil(BAND))
        .into_par_iter()
        .map(move |b| Rect {
            x: 0,
            y: (b * BAND).cast_signed(),
            width,
            height: BAND.min(height - b * BAND),
        })
}

/// The sRGB version of a band of `image`.
fn srgb(image: &Image, rect: Rect) -> Result<Image> {
    Ok(from_working(&image.region(rect), &OutputProfile::Space(ColorSpace::Srgb))?.0)
}

/// How each pixel of `image` is clipped in sRGB (row-major).
///
/// # Errors
///
/// If the color conversion fails.
pub fn clipping(image: &Image) -> Result<Vec<Clip>> {
    let (w, h) = (image.width(), image.height());
    let parts: Vec<Vec<Clip>> = bands(w, h)
        .map(|rect| {
            let band = srgb(image, rect)?;
            let planes = band.planes();
            Ok((0..band.pixel_count())
                .map(|i| classify(planes.iter().map(move |p| p[i])))
                .collect())
        })
        .collect::<Result<_>>()?;
    Ok(parts.concat())
}

/// The strongest clipping in each `factor × factor` block, so that single
/// clipped pixels stay visible in a reduced view.
fn shrink_clipping(mask: &[Clip], width: usize, height: usize, factor: usize) -> Vec<Clip> {
    let step = factor.max(1);
    let columns = width.div_ceil(step);
    let mut out = vec![Clip::None; columns * height.div_ceil(step)];
    for (i, &clip) in mask.iter().enumerate() {
        let cell = &mut out[i / width / step * columns + i % width / step];
        *cell = (*cell).max(clip);
    }
    out
}

/// Counts of the 8-bit sRGB values of a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Histogram {
    /// 256 bins each of red, green, blue and luminance (Rec. 709 weights of
    /// the encoded values); gray images count their one channel in all four.
    pub bins: [Vec<u64>; 4],
    /// Pixels with clipped highlights and clipped shadows.
    pub clipped: (u64, u64),
    /// Pixels counted.
    pub pixels: u64,
}

fn bin(value: f32) -> usize {
    (value.clamp(0.0, 1.0) * 255.0).round() as usize
}

/// The histogram of `image` at full resolution, in sRGB.
///
/// # Errors
///
/// If the color conversion fails.
pub fn histogram(image: &Image) -> Result<Histogram> {
    let empty = || Histogram {
        bins: std::array::from_fn(|_| vec![0; 256]),
        clipped: (0, 0),
        pixels: 0,
    };
    bands(image.width(), image.height())
        .map(|rect| {
            let band = srgb(image, rect)?;
            let planes = band.planes();
            let mut counts = empty();
            // Gray images count their one channel as red, green and blue.
            let last = planes.len() - 1;
            let (red, green, blue) = (&planes[0], &planes[last.min(1)], &planes[last.min(2)]);
            for ((&r, &g), &b) in red.iter().zip(green).zip(blue) {
                let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                for (bins, value) in counts.bins.iter_mut().zip([r, g, b, luminance]) {
                    bins[bin(value)] += 1;
                }
                match classify([r, g, b].into_iter()) {
                    Clip::Highlight => counts.clipped.0 += 1,
                    Clip::Shadow => counts.clipped.1 += 1,
                    Clip::None => {}
                }
            }
            counts.pixels = band.pixel_count() as u64;
            Ok(counts)
        })
        .try_reduce(empty, |mut a, b| {
            for (sum, part) in a.bins.iter_mut().zip(&b.bins) {
                for (s, p) in sum.iter_mut().zip(part) {
                    *s += p;
                }
            }
            a.clipped = (a.clipped.0 + b.clipped.0, a.clipped.1 + b.clipped.1);
            a.pixels += b.pixels;
            Ok(a)
        })
}

/// An sRGB view of `image` for the viewer: reduced to `max_size`, as JPEG or
/// PNG, with clipped pixels marked when asked.
///
/// # Errors
///
/// If color conversion or encoding fails.
///
/// # Panics
///
/// Never: the reduced planes have matching sizes.
pub fn view(image: &Image, options: ViewOptions) -> Result<Vec<u8>> {
    let (w, h) = (image.width(), image.height());
    let factor = Plane::factor_for(w, h, options.max_size);
    let small = if factor > 1 {
        let planes: Vec<Vec<f32>> = (0..image.channels())
            .map(|c| Plane::channel(image, c).shrink(factor).data)
            .collect();
        Image::from_planes(w.div_ceil(factor), h.div_ceil(factor), planes)
            .expect("planes of one size")
    } else {
        image.clone()
    };
    // Marks need color: a gray image is shown as RGB then.
    let small = if options.clipping && small.channels() == 1 {
        let gray = small.into_planes().remove(0);
        Image::from_planes(w.div_ceil(factor), h.div_ceil(factor), vec![gray; 3])
            .expect("planes of one size")
    } else {
        small
    };
    let (mut pixels, icc) = from_working(&small, &OutputProfile::Space(ColorSpace::Srgb))?;
    if options.clipping {
        let marks = shrink_clipping(&clipping(image)?, w, h, factor);
        mark(&mut pixels, &marks);
    }
    let metadata = OutputMetadata {
        icc_profile: Some(icc),
        ..OutputMetadata::default()
    };
    let format = if options.lossless {
        OutputFormat::Png {
            depth: SampleDepth::Uint8,
        }
    } else {
        OutputFormat::Jpeg {
            quality: 90,
            subsampling: Subsampling::Half,
        }
    };
    Ok(encode(&pixels, format, &metadata)?)
}

/// Clipped highlights in red, clipped shadows in blue.
fn mark(pixels: &mut Image, marks: &[Clip]) {
    let colors = |clip: Clip| match clip {
        Clip::Highlight => Some([1.0, 0.0, 0.0]),
        Clip::Shadow => Some([0.0, 0.35, 1.0]),
        Clip::None => None,
    };
    for (i, &clip) in marks.iter().enumerate() {
        if let Some(color) = colors(clip) {
            for (c, value) in color.into_iter().enumerate() {
                pixels.plane_mut(c)[i] = value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use stackwerk_io::decode;

    use super::*;

    /// A working-space RGB image whose pixels are `values` (all channels).
    fn rgb(width: usize, height: usize, values: &[f32]) -> Image {
        let plane = values.to_vec();
        Image::from_planes(width, height, vec![plane.clone(), plane.clone(), plane]).unwrap()
    }

    #[test]
    fn classifies_clipped_pixels() {
        assert_eq!(classify([1.0, 0.2, 0.2].into_iter()), Clip::Highlight);
        assert_eq!(classify([0.0, 0.0, 0.0].into_iter()), Clip::Shadow);
        assert_eq!(classify([0.0, 0.5, 0.0].into_iter()), Clip::None);
        // Over-bright, black and mid gray in the working space.
        let image = rgb(3, 1, &[4.0, 0.0, 0.2]);
        assert_eq!(
            clipping(&image).unwrap(),
            [Clip::Highlight, Clip::Shadow, Clip::None]
        );
        // The strongest mark of each block survives a reduction.
        let mask = [
            Clip::Shadow,
            Clip::None,
            Clip::None,
            Clip::None,
            Clip::Highlight,
            Clip::Shadow,
        ];
        assert_eq!(
            shrink_clipping(&mask, 3, 2, 2),
            [Clip::Highlight, Clip::Shadow]
        );
    }

    #[test]
    fn counts_every_pixel_in_bands() {
        // More rows than one band.
        let height = BAND * 2 + 3;
        let values: Vec<f32> = (0..2 * height)
            .map(|i| match i % 4 {
                0 => 4.0,
                1 => 0.0,
                _ => 0.2,
            })
            .collect();
        let counts = histogram(&rgb(2, height, &values)).unwrap();
        let pixels = 2 * height as u64;
        assert_eq!(counts.pixels, pixels);
        for bins in &counts.bins {
            assert_eq!(bins.iter().sum::<u64>(), pixels);
            assert_eq!(bins[255] + bins[0], counts.clipped.0 + counts.clipped.1);
        }
        let count = |rest: usize| (0..2 * height).filter(|i| i % 4 == rest).count() as u64;
        assert_eq!(counts.clipped, (count(0), count(1)));
        // A gray image counts its channel as red, green and blue.
        let gray = Image::from_planes(2, 1, vec![vec![0.0, 4.0]]).unwrap();
        let counts = histogram(&gray).unwrap();
        for bins in &counts.bins {
            assert_eq!((bins[0], bins[255]), (1, 1));
        }
        assert_eq!(counts.clipped, (1, 1));
    }

    #[test]
    fn images_without_a_color_model_fail() {
        // Two channels are neither gray nor RGB.
        let odd = Image::from_planes(1, 1, vec![vec![0.5], vec![0.5]]).unwrap();
        assert!(clipping(&odd).is_err());
        assert!(histogram(&odd).is_err());
        let options = ViewOptions {
            max_size: 8,
            lossless: true,
            clipping: true,
        };
        assert!(view(&odd, options).is_err());
    }

    #[test]
    fn views_are_lossless_or_small_with_marks() {
        let image = rgb(4, 2, &[4.0, 0.2, 0.2, 0.2, 0.2, 0.2, 0.2, 0.0]);
        let options = ViewOptions {
            max_size: 64,
            lossless: true,
            clipping: false,
        };
        let plain = decode(&view(&image, options).unwrap()).unwrap().image;
        assert_eq!((plain.width(), plain.height()), (4, 2));
        assert_eq!(plain.get(0, 0, 0), 1.0);
        let marked = decode(
            &view(
                &image,
                ViewOptions {
                    clipping: true,
                    ..options
                },
            )
            .unwrap(),
        )
        .unwrap()
        .image;
        // Red highlights, blue shadows, the rest unchanged.
        assert_eq!(
            [
                marked.get(0, 0, 0),
                marked.get(1, 0, 0),
                marked.get(2, 0, 0)
            ],
            [1.0, 0.0, 0.0]
        );
        assert_eq!(marked.get(2, 3, 1), 1.0);
        assert_eq!(marked.get(0, 1, 0), plain.get(0, 1, 0));
        // Reduced to half: the marks of each block are kept.
        let small = decode(
            &view(
                &image,
                ViewOptions {
                    max_size: 2,
                    clipping: true,
                    ..options
                },
            )
            .unwrap(),
        )
        .unwrap()
        .image;
        assert_eq!((small.width(), small.height()), (2, 1));
        assert_eq!(small.get(0, 0, 0), 1.0);
        assert_eq!(small.get(2, 1, 0), 1.0);
        // JPEG for quick views; gray images get colored marks.
        let jpeg = view(
            &image,
            ViewOptions {
                lossless: false,
                ..options
            },
        )
        .unwrap();
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
        let gray = Image::from_planes(2, 1, vec![vec![4.0, 0.2]]).unwrap();
        let shown = decode(
            &view(
                &gray,
                ViewOptions {
                    clipping: true,
                    ..options
                },
            )
            .unwrap(),
        )
        .unwrap()
        .image;
        assert_eq!(shown.channels(), 3);
        assert_eq!(shown.get(1, 0, 0), 0.0);
    }
}
