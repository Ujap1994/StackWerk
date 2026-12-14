//! Resampling of frames into the reference geometry.

use rayon::prelude::*;
use stackwerk_core::{Image, Rect};

use crate::chromatic::Radial;
use crate::exposure::Exposure;
use crate::stack::FrameAlignment;
use crate::transform::Transform;

/// The interpolation kernel used when frames are resampled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Interpolation {
    /// 2 × 2 taps; softest, no overshoot.
    Bilinear,
    /// 4 × 4 taps, Catmull–Rom cubic (E. Catmull, R. Rom, "A class of local
    /// interpolating splines", 1974); sharp with little overshoot.
    #[default]
    Bicubic,
    /// 6 × 6 taps, Lanczos window (C. E. Duchon, "Lanczos filtering in one
    /// and two dimensions", J. Applied Meteorology 18, 1979); sharpest.
    Lanczos3,
}

/// Bilinear weights of the taps at `floor(x)` and `floor(x) + 1`, where
/// `t = x − floor(x)`.
fn bilinear_weights(t: f64) -> [f64; 2] {
    [1.0 - t, t]
}

/// Catmull–Rom weights of the taps from `floor(x) − 1` to `floor(x) + 2`:
/// the cubic pieces at distances 1 + t, t, 1 − t and 2 − t, multiplied out
/// (they sum to 1).
fn bicubic_weights(t: f64) -> [f64; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        -0.5 * t3 + t2 - 0.5 * t,
        1.5 * t3 - 2.5 * t2 + 1.0,
        -1.5 * t3 + 2.0 * t2 + 0.5 * t,
        0.5 * t3 - 0.5 * t2,
    ]
}

/// The Lanczos window at distance `d` (zero from 3 pixels on).
fn lanczos3(d: f64) -> f64 {
    let d = d.abs();
    if d < 1e-9 {
        1.0
    } else if d < 3.0 {
        let x = std::f64::consts::PI * d;
        3.0 * x.sin() * (x / 3.0).sin() / (x * x)
    } else {
        0.0
    }
}

/// Normalized Lanczos weights of the taps from `floor(x) − 2` to `floor(x) + 3`.
fn lanczos_weights(t: f64) -> [f64; 6] {
    let mut out = [0.0; 6];
    for (k, w) in out.iter_mut().enumerate() {
        *w = lanczos3(k as f64 - 2.0 - t);
    }
    let sum: f64 = out.iter().sum();
    out.map(|w| w / sum)
}

/// The kernel sum of `N × N` taps around `(x, y)`, clamped to the plane.
#[inline]
fn kernel_sample<const N: usize>(
    plane: &[f32],
    width: usize,
    height: usize,
    (x, y): (f64, f64),
    weights: impl Fn(f64) -> [f64; N],
) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (wx, wy) = (weights(x - fx), weights(y - fy));
    let radius = (N / 2) as isize;
    let (x0, y0) = (fx as isize + 1 - radius, fy as isize + 1 - radius);
    let (max_x, max_y) = (width as isize - 1, height as isize - 1);
    let last = N as isize - 1;
    let mut sum = 0.0;
    // Inside the plane the taps need no clamping (the same sums, faster).
    if (0..=max_x - last).contains(&x0) && (0..=max_y - last).contains(&y0) {
        let (x0, y0) = (x0 as usize, y0 as usize);
        for (j, wyj) in wy.iter().enumerate() {
            let row = &plane[(y0 + j) * width + x0..][..N];
            let mut acc = 0.0;
            for (wxi, &value) in wx.iter().zip(row) {
                acc += wxi * f64::from(value);
            }
            sum += wyj * acc;
        }
        return sum as f32;
    }
    for (j, wyj) in wy.iter().enumerate() {
        let row = (y0 + j as isize).clamp(0, max_y) as usize * width;
        let mut acc = 0.0;
        for (i, wxi) in wx.iter().enumerate() {
            acc += wxi * f64::from(plane[row + (x0 + i as isize).clamp(0, max_x) as usize]);
        }
        sum += wyj * acc;
    }
    sum as f32
}

/// Samples a plane at a fractional position (clamped to the border).
#[must_use]
pub fn sample(
    plane: &[f32],
    width: usize,
    height: usize,
    (x, y): (f64, f64),
    kind: Interpolation,
) -> f32 {
    match kind {
        Interpolation::Bilinear => kernel_sample(plane, width, height, (x, y), bilinear_weights),
        Interpolation::Bicubic => kernel_sample(plane, width, height, (x, y), bicubic_weights),
        Interpolation::Lanczos3 => kernel_sample(plane, width, height, (x, y), lanczos_weights),
    }
}

/// A frame resampled into the reference geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct Warped {
    /// The aligned image (exposure and chromatic aberration corrected).
    pub image: Image,
    /// Whether each pixel had frame data (false where the frame did not
    /// reach after the transform).
    pub valid: Vec<bool>,
}

/// The part of the output a channel is resampled for: `width × height`
/// pixels from (`x`, `y`) in reference coordinates.
#[derive(Debug, Clone, Copy)]
struct Area {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

/// Resamples one channel with an `N × N` kernel over `area`.
#[allow(clippy::too_many_arguments)] // the parts of one resampling
fn warp_channel<const N: usize>(
    source: &[f32],
    w: usize,
    h: usize,
    t: &Transform,
    radial: Option<Radial>,
    exposure: Exposure,
    weights: impl Fn(f64) -> [f64; N] + Copy + Sync,
    area: Area,
) -> Vec<f32> {
    let mut out = vec![0.0f32; area.width * area.height];
    out.par_chunks_mut(area.width)
        .enumerate()
        .for_each(|(row_index, row)| {
            let y = area.y + row_index;
            for (column, value) in row.iter_mut().enumerate() {
                let x = area.x + column;
                let mut q = t.apply((x as f64, y as f64));
                if let Some(r) = radial {
                    q = r.apply(q, w, h);
                }
                *value = exposure
                    .correct(kernel_sample(source, w, h, q, weights))
                    .max(0.0);
            }
        });
    out
}

/// Resamples `image` with its alignment: geometry, chromatic aberration and
/// exposure. Negative values from kernel overshoot are clipped to zero. The
/// frame is taken over: each source channel is freed once it is resampled.
///
/// # Panics
///
/// Never: the output planes always have the input size.
#[must_use]
pub fn warp_frame(image: Image, alignment: &FrameAlignment, kind: Interpolation) -> Warped {
    let (w, h, channels) = (image.width(), image.height(), image.channels());
    let t = alignment.transform;
    let (max_x, max_y) = (w as f64 - 1.0 + 1e-6, h as f64 - 1.0 + 1e-6);
    let mut valid = vec![false; w * h];
    valid.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        for (x, v) in row.iter_mut().enumerate() {
            let (fx, fy) = t.apply((x as f64, y as f64));
            *v = fx >= -1e-6 && fy >= -1e-6 && fx <= max_x && fy <= max_y;
        }
    });
    let area = Area {
        x: 0,
        y: 0,
        width: w,
        height: h,
    };
    let planes = image
        .into_planes()
        .into_iter()
        .enumerate()
        .map(|(c, source)| warp_plane(&source, (w, h), (c, channels), alignment, kind, area))
        .collect();
    let image = Image::from_planes(w, h, planes).expect("planes of the input size");
    Warped { image, valid }
}

/// Resamples channel `c` of `channels` of a `w × h` frame over `area`.
fn warp_plane(
    source: &[f32],
    (w, h): (usize, usize),
    (c, channels): (usize, usize),
    alignment: &FrameAlignment,
    kind: Interpolation,
    area: Area,
) -> Vec<f32> {
    let radial = match alignment.chromatic.filter(|_| channels >= 3) {
        Some(ca) if c == 0 => Some(ca.red),
        Some(ca) if c == 2 => Some(ca.blue),
        _ => None,
    };
    let exposure = alignment.exposure.get(c).copied().unwrap_or_default();
    let t = &alignment.transform;
    match kind {
        Interpolation::Bilinear => {
            warp_channel(source, w, h, t, radial, exposure, bilinear_weights, area)
        }
        Interpolation::Bicubic => {
            warp_channel(source, w, h, t, radial, exposure, bicubic_weights, area)
        }
        Interpolation::Lanczos3 => {
            warp_channel(source, w, h, t, radial, exposure, lanczos_weights, area)
        }
    }
}

/// Resamples only the part `rect` (in reference coordinates, inside the
/// frame) of `image` with its alignment, as [`warp_frame`] would: for
/// looking at a detail of an aligned frame without resampling all of it.
/// Where the transform reaches outside the frame, its border is extended.
///
/// # Panics
///
/// If `rect` is empty.
#[must_use]
pub fn warp_region(
    image: &Image,
    alignment: &FrameAlignment,
    kind: Interpolation,
    rect: Rect,
) -> Image {
    let area = Area {
        x: rect.x.unsigned_abs(),
        y: rect.y.unsigned_abs(),
        width: rect.width,
        height: rect.height,
    };
    let (w, h, channels) = (image.width(), image.height(), image.channels());
    let planes = (0..channels)
        .map(|c| warp_plane(image.plane(c), (w, h), (c, channels), alignment, kind, area))
        .collect();
    Image::from_planes(rect.width, rect.height, planes).expect("a region of pixels")
}

/// Copies `source` into `target` wherever `valid` is false.
///
/// # Panics
///
/// If the images differ in size or channels.
pub fn fill_invalid(target: &mut Image, valid: &[bool], source: &Image) {
    assert!(
        (target.width(), target.height(), target.channels())
            == (source.width(), source.height(), source.channels()),
        "images must match"
    );
    for c in 0..target.channels() {
        let from = source.plane(c);
        for ((value, &ok), &replacement) in target.plane_mut(c).iter_mut().zip(valid).zip(from) {
            if !ok {
                *value = replacement;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chromatic::{ChromaticAberration, Radial};
    use crate::exposure::Exposure;
    use crate::transform::Transform;

    /// The kernel sum with every tap clamped to the plane.
    fn clamped(
        plane: &[f32],
        width: usize,
        height: usize,
        (x, y): (f64, f64),
        kind: Interpolation,
    ) -> f32 {
        let (fx, fy) = (x.floor(), y.floor());
        let weights = |t: f64| -> Vec<f64> {
            match kind {
                Interpolation::Bilinear => bilinear_weights(t).to_vec(),
                Interpolation::Bicubic => bicubic_weights(t).to_vec(),
                Interpolation::Lanczos3 => lanczos_weights(t).to_vec(),
            }
        };
        let (wx, wy) = (weights(x - fx), weights(y - fy));
        let radius = (wx.len() / 2) as isize;
        let (x0, y0) = (fx as isize + 1 - radius, fy as isize + 1 - radius);
        let mut sum = 0.0;
        for (j, wyj) in wy.iter().enumerate() {
            let row = (y0 + j as isize).clamp(0, height as isize - 1) as usize * width;
            let mut acc = 0.0;
            for (i, wxi) in wx.iter().enumerate() {
                acc += wxi
                    * f64::from(
                        plane[row + (x0 + i as isize).clamp(0, width as isize - 1) as usize],
                    );
            }
            sum += wyj * acc;
        }
        sum as f32
    }

    #[test]
    fn samples_inside_and_at_every_border_like_the_clamped_kernel() {
        let (w, h) = (13, 11);
        let plane: Vec<f32> = (0..w * h).map(|i| ((i * 37) % 19) as f32 / 7.0).collect();
        for kind in [
            Interpolation::Bilinear,
            Interpolation::Bicubic,
            Interpolation::Lanczos3,
        ] {
            for y in [-2.3, 0.4, 2.7, 5.5, 9.2, 10.6, 12.1] {
                for x in [-1.7, 0.2, 3.3, 6.5, 11.4, 12.8, 14.0] {
                    assert_eq!(
                        sample(&plane, w, h, (x, y), kind),
                        clamped(&plane, w, h, (x, y), kind),
                        "{kind:?} ({x}, {y})"
                    );
                }
            }
        }
    }

    fn ramp() -> Image {
        Image::from_planes(
            8,
            6,
            vec![(0..48).map(|i| (i % 8) as f32 / 8.0 + 0.1).collect(); 3],
        )
        .unwrap()
    }

    #[test]
    fn kernels_reproduce_linear_ramps() {
        let image = ramp();
        for kind in [
            Interpolation::Bilinear,
            Interpolation::Bicubic,
            Interpolation::Lanczos3,
        ] {
            let value = sample(image.plane(0), 8, 6, (3.25, 2.5), kind);
            // Lanczos reproduces ramps only approximately.
            let tolerance = if kind == Interpolation::Lanczos3 {
                5e-3
            } else {
                1e-6
            };
            assert!(
                (value - (3.25 / 8.0 + 0.1)).abs() < tolerance,
                "{kind:?} {value}"
            );
            let exact = sample(image.plane(0), 8, 6, (5.0, 1.0), kind);
            assert!((exact - (5.0 / 8.0 + 0.1)).abs() < 1e-6, "{kind:?}");
        }
        assert_eq!(Interpolation::default(), Interpolation::Bicubic);
        assert_eq!(lanczos3(3.5), 0.0);
        // The multiplied-out Catmull–Rom weights follow the piecewise kernel.
        let catmull_rom = |d: f64| {
            let d = d.abs();
            if d < 1.0 {
                (1.5 * d - 2.5) * d * d + 1.0
            } else {
                ((-0.5 * d + 2.5) * d - 4.0) * d + 2.0
            }
        };
        for t in [0.0, 0.25, 0.5, 0.9] {
            let weights = bicubic_weights(t);
            for (k, w) in weights.iter().enumerate() {
                assert!(
                    (w - catmull_rom(k as f64 - 1.0 - t)).abs() < 1e-12,
                    "{t} {k}"
                );
            }
            assert!((weights.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        }
        // Clamped at the border.
        assert!(
            (sample(image.plane(0), 8, 6, (-5.0, -5.0), Interpolation::Bicubic) - 0.1).abs() < 1e-6
        );
    }

    #[test]
    fn warps_with_exposure_and_validity() {
        let image = ramp();
        let alignment = FrameAlignment {
            transform: Transform::translation(1.0, 0.0),
            exposure: vec![Exposure {
                gain: 2.0,
                offset: 0.0,
            }],
            ..FrameAlignment::reference(0, 3)
        };
        let warped = warp_frame(image.clone(), &alignment, Interpolation::Bicubic);
        assert!((warped.image.get(0, 2, 2) - f32::midpoint(3.0 / 8.0, 0.1)).abs() < 1e-6);
        assert!((warped.image.get(1, 2, 2) - (3.0 / 8.0 + 0.1)).abs() < 1e-6);
        assert!(warped.valid[6]);
        assert!(!warped.valid[7]);
    }

    #[test]
    fn corrects_chromatic_aberration_per_channel() {
        let image = ramp();
        let ca = ChromaticAberration {
            red: Radial { a: 0.1, b: 0.0 },
            blue: Radial { a: -0.1, b: 0.0 },
        };
        let alignment = FrameAlignment {
            chromatic: Some(ca),
            ..FrameAlignment::reference(0, 3)
        };
        let warped = warp_frame(image.clone(), &alignment, Interpolation::Bilinear);
        let (r, g, b) = (
            warped.image.get(0, 7, 3),
            warped.image.get(1, 7, 3),
            warped.image.get(2, 7, 3),
        );
        assert!(r > g - 1e-6, "{r} {g}");
        assert!(b < g, "{b} {g}");
        let gray = Image::from_planes(8, 6, vec![vec![0.5; 48]]).unwrap();
        let alignment = FrameAlignment {
            chromatic: Some(ca),
            exposure: Vec::new(),
            ..FrameAlignment::reference(0, 1)
        };
        assert_eq!(
            warp_frame(gray.clone(), &alignment, Interpolation::Bicubic).image,
            gray
        );
    }

    #[test]
    fn regions_match_the_whole_frame() {
        let image = ramp();
        let ca = ChromaticAberration {
            red: Radial { a: 0.1, b: 0.0 },
            blue: Radial { a: -0.1, b: 0.0 },
        };
        let alignment = FrameAlignment {
            transform: Transform::translation(0.7, -0.3),
            chromatic: Some(ca),
            ..FrameAlignment::reference(0, 3)
        };
        for kind in [
            Interpolation::Bilinear,
            Interpolation::Bicubic,
            Interpolation::Lanczos3,
        ] {
            let whole = warp_frame(image.clone(), &alignment, kind).image;
            let rect = Rect {
                x: 2,
                y: 1,
                width: 4,
                height: 3,
            };
            assert_eq!(
                warp_region(&image, &alignment, kind, rect),
                whole.region(rect)
            );
        }
    }

    #[test]
    fn negative_overshoot_is_clipped() {
        let mut spike = vec![0.0f32; 64];
        spike[27] = 1.0;
        let image = Image::from_planes(8, 8, vec![spike]).unwrap();
        let alignment = FrameAlignment {
            transform: Transform::translation(0.5, 0.5),
            ..FrameAlignment::reference(0, 1)
        };
        let warped = warp_frame(image.clone(), &alignment, Interpolation::Lanczos3);
        assert!(warped.image.plane(0).iter().all(|&v| v >= 0.0));
    }

    #[test]
    fn fills_invalid_pixels() {
        let mut target = Image::from_planes(2, 1, vec![vec![1.0, 2.0]]).unwrap();
        let source = Image::from_planes(2, 1, vec![vec![5.0, 6.0]]).unwrap();
        fill_invalid(&mut target, &[true, false], &source);
        assert_eq!(target.plane(0), &[1.0, 6.0]);
    }

    #[test]
    #[should_panic(expected = "images must match")]
    fn fill_needs_matching_images() {
        let mut target = Image::from_planes(2, 1, vec![vec![1.0, 2.0]]).unwrap();
        fill_invalid(
            &mut target,
            &[true, true],
            &Image::from_planes(1, 1, vec![vec![0.0]]).unwrap(),
        );
    }
}
