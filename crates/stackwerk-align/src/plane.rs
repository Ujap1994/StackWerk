//! A single-channel float image with the sampling helpers alignment needs.

use rayon::prelude::*;
use stackwerk_core::Image;

/// One channel of an image.
#[derive(Debug, Clone, PartialEq)]
pub struct Plane {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// Row-major values.
    pub data: Vec<f32>,
}

impl Plane {
    /// A plane from its values.
    ///
    /// # Panics
    ///
    /// If `data` does not hold `width × height` values.
    #[must_use]
    pub fn new(width: usize, height: usize, data: Vec<f32>) -> Self {
        assert_eq!(data.len(), width * height, "plane size");
        Self {
            width,
            height,
            data,
        }
    }

    /// Luminance of an image (Rec. 2020 weights for RGB, the plane itself for gray).
    #[must_use]
    pub fn luminance(image: &Image) -> Self {
        let data = if image.channels() >= 3 {
            let (r, g, b) = (image.plane(0), image.plane(1), image.plane(2));
            (0..image.pixel_count())
                .into_par_iter()
                .map(|i| 0.2627 * r[i] + 0.6780 * g[i] + 0.0593 * b[i])
                .collect()
        } else {
            image.plane(0).to_vec()
        };
        Self::new(image.width(), image.height(), data)
    }

    /// One channel of an image.
    #[must_use]
    pub fn channel(image: &Image, channel: usize) -> Self {
        Self::new(image.width(), image.height(), image.plane(channel).to_vec())
    }

    /// The value at integer coordinates (clamped to the border).
    #[must_use]
    pub fn at(&self, x: isize, y: isize) -> f32 {
        let xx = x.clamp(0, self.width as isize - 1) as usize;
        let yy = y.clamp(0, self.height as isize - 1) as usize;
        self.data[yy * self.width + xx]
    }

    /// Bilinear sample at a fractional position (clamped to the border).
    #[must_use]
    pub fn sample(&self, x: f64, y: f64) -> f32 {
        let (fx, fy) = (x.floor(), y.floor());
        let (tx, ty) = ((x - fx) as f32, (y - fy) as f32);
        let (ix, iy) = (fx as isize, fy as isize);
        let top = self.at(ix, iy) * (1.0 - tx) + self.at(ix + 1, iy) * tx;
        let bottom = self.at(ix, iy + 1) * (1.0 - tx) + self.at(ix + 1, iy + 1) * tx;
        top * (1.0 - ty) + bottom * ty
    }

    /// Central-difference gradients (x and y).
    #[must_use]
    pub fn gradients(&self) -> (Self, Self) {
        let (w, h) = (self.width, self.height);
        let mut gx = vec![0.0; w * h];
        let mut gy = vec![0.0; w * h];
        for y in 0..h {
            for x in 0..w {
                let (xi, yi) = (x as isize, y as isize);
                gx[y * w + x] = (self.at(xi + 1, yi) - self.at(xi - 1, yi)) / 2.0;
                gy[y * w + x] = (self.at(xi, yi + 1) - self.at(xi, yi - 1)) / 2.0;
            }
        }
        (Self::new(w, h, gx), Self::new(w, h, gy))
    }

    /// One pass of the [1 4 6 4 1]/16 kernel along rows (`horizontal`) or
    /// columns, keeping every `step`-th sample, clamped at the border. Rows
    /// are computed in parallel.
    fn binomial(&self, horizontal: bool, step: usize) -> Self {
        const K: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
        let (w, h) = if horizontal {
            (self.width.div_ceil(step), self.height)
        } else {
            (self.width, self.height.div_ceil(step))
        };
        let mut data = vec![0.0f32; w * h];
        let width = self.width;
        if horizontal {
            let last = width as isize - 1;
            data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                let line = &self.data[y * width..(y + 1) * width];
                let at = |x: isize| line[x.clamp(0, last) as usize];
                for (x, value) in row.iter_mut().enumerate() {
                    let c = (step * x) as isize;
                    *value = if c >= 2 && c + 2 <= last {
                        let t = &line[c as usize - 2..][..5];
                        K[0] * t[0] + K[1] * t[1] + K[2] * t[2] + K[3] * t[3] + K[4] * t[4]
                    } else {
                        K[0] * at(c - 2)
                            + K[1] * at(c - 1)
                            + K[2] * at(c)
                            + K[3] * at(c + 1)
                            + K[4] * at(c + 2)
                    };
                }
            });
        } else {
            let last = self.height as isize - 1;
            data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                let c = (step * y) as isize;
                let t: [&[f32]; 5] = std::array::from_fn(|k| {
                    let r = (c + k as isize - 2).clamp(0, last) as usize;
                    &self.data[r * width..(r + 1) * width]
                });
                for (x, value) in row.iter_mut().enumerate() {
                    *value = K[0] * t[0][x]
                        + K[1] * t[1][x]
                        + K[2] * t[2][x]
                        + K[3] * t[3][x]
                        + K[4] * t[4][x];
                }
            });
        }
        Self::new(w, h, data)
    }

    /// A light [1 4 6 4 1]/16 blur (σ ≈ 1 px): gradients of the smoothed image
    /// match how its interpolated values change.
    #[must_use]
    pub fn smoothed(&self) -> Self {
        self.binomial(true, 1).binomial(false, 1)
    }

    /// Box-filtered reduction by an integer factor: output pixel `(x, y)`
    /// averages the input block starting at `(x·f, y·f)`, so its center lies
    /// at `x·f + (f − 1)/2` in input pixels.
    #[must_use]
    pub fn shrink(&self, factor: usize) -> Self {
        self.shrink_with(factor, |v| v)
    }

    /// [`Plane::shrink`] of `map(value)`; output rows are computed in parallel.
    pub(crate) fn shrink_with(&self, factor: usize, map: impl Fn(f32) -> f32 + Sync) -> Self {
        let f = factor.max(1);
        let (w, h) = (self.width.div_ceil(f), self.height.div_ceil(f));
        let mut data = vec![0.0f32; w * h];
        data.par_chunks_mut(w).enumerate().for_each(|(row, out)| {
            let (top, bottom) = (row * f, ((row + 1) * f).min(self.height));
            let mut sums = vec![0.0f64; w];
            for y in top..bottom {
                let line = &self.data[y * self.width..(y + 1) * self.width];
                for (sum, block) in sums.iter_mut().zip(line.chunks(f)) {
                    for &value in block {
                        *sum += f64::from(map(value));
                    }
                }
            }
            for (x, (value, sum)) in out.iter_mut().zip(&sums).enumerate() {
                let columns = (self.width - x * f).min(f);
                *value = (sum / (columns * (bottom - top)) as f64) as f32;
            }
        });
        Self::new(w, h, data)
    }

    /// The shrink factor that brings the longer side to at most `size` pixels.
    #[must_use]
    pub fn factor_for(width: usize, height: usize, size: usize) -> usize {
        width.max(height).div_ceil(size.max(1)).max(1)
    }

    /// Half size: a [1 4 6 4 1]/16 blur, then every second pixel.
    #[must_use]
    pub fn downsample(&self) -> Self {
        self.binomial(true, 2).binomial(false, 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_and_differentiates() {
        let plane = Plane::new(3, 2, vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        assert_eq!(plane.sample(0.5, 0.5), 2.0);
        assert_eq!(plane.sample(-4.0, 9.0), 3.0);
        assert_eq!(plane.at(5, -1), 2.0);
        let (gx, gy) = plane.gradients();
        assert_eq!(gx.data[1], 1.0);
        assert_eq!(gx.data[0], 0.5);
        assert_eq!(gy.data[1], 1.5);
    }

    #[test]
    fn downsamples_constant_planes_exactly() {
        let plane = Plane::new(5, 4, vec![0.7; 20]);
        let small = plane.downsample();
        assert_eq!((small.width, small.height), (3, 2));
        assert!(small.data.iter().all(|v| (v - 0.7).abs() < 1e-6));
        assert!(plane.smoothed().data.iter().all(|v| (v - 0.7).abs() < 1e-6));
        let mut impulse = Plane::new(5, 5, vec![0.0; 25]);
        impulse.data[12] = 1.0;
        let smooth = impulse.smoothed();
        assert!((smooth.data.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!((smooth.data[12] - 0.140_625).abs() < 1e-6);
    }

    #[test]
    fn shrinks_by_box_averages() {
        let plane = Plane::new(3, 2, vec![1.0, 3.0, 5.0, 3.0, 5.0, 7.0]);
        let small = plane.shrink(2);
        assert_eq!((small.width, small.height), (2, 1));
        assert_eq!(small.data, vec![3.0, 6.0]);
        assert_eq!(plane.shrink(0), plane);
        assert_eq!(Plane::factor_for(7008, 4672, 256), 28);
        assert_eq!(Plane::factor_for(100, 50, 256), 1);
        assert_eq!(Plane::factor_for(100, 50, 0), 100);
    }

    #[test]
    fn reads_images() {
        let rgb = Image::from_planes(1, 1, vec![vec![1.0], vec![1.0], vec![1.0]]).unwrap();
        assert!((Plane::luminance(&rgb).data[0] - 1.0).abs() < 1e-6);
        let gray = Image::from_planes(1, 1, vec![vec![0.3]]).unwrap();
        assert_eq!(Plane::luminance(&gray).data, vec![0.3]);
        assert_eq!(Plane::channel(&rgb, 2).data, vec![1.0]);
    }

    #[test]
    #[should_panic(expected = "plane size")]
    fn checks_its_size() {
        let _ = Plane::new(2, 2, vec![0.0]);
    }
}
