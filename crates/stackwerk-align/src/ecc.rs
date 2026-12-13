//! Image alignment by maximizing the enhanced correlation coefficient (ECC):
//! G. D. Evangelidis, E. Z. Psarakis, "Parametric image alignment using
//! enhanced correlation coefficient maximization", IEEE PAMI 30(10), 2008.
//!
//! The criterion compares zero-mean, normalized images, so it is invariant to
//! differences in brightness and contrast (exposure flicker). Each iteration
//! solves a closed-form linear problem; a Gaussian pyramid runs it from coarse
//! to fine. All sums are gathered in a single parallel pass without per-pixel
//! buffers, so full-resolution frames stay within the memory budget.

use rayon::prelude::*;

use crate::plane::Plane;
use crate::transform::Transform;

/// The largest number of warp parameters (homography).
pub(crate) const MAX_PARAMETERS: usize = 8;

/// A parameter vector.
pub(crate) type Parameters = [f64; MAX_PARAMETERS];

/// How frames may move relative to the reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MotionModel {
    /// Shift only (2 parameters).
    Translation,
    /// Shift, rotation and uniform scale (4 parameters); covers focus breathing.
    #[default]
    Similarity,
    /// General linear map plus shift (6 parameters).
    Affine,
    /// Projective transform (8 parameters).
    Homography,
}

/// Options of the ECC refinement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EccOptions {
    /// Motion model.
    pub model: MotionModel,
    /// Pyramid levels below full resolution to start from.
    pub levels: usize,
    /// Iteration limit per level.
    pub max_iterations: usize,
    /// Stop when an update moves no image corner by more than this many
    /// pixels (at full resolution; coarser levels stop earlier).
    pub tolerance: f64,
    /// Pixels used per iteration at most; larger levels use a regular grid of
    /// samples.
    pub max_samples: usize,
}

impl Default for EccOptions {
    fn default() -> Self {
        Self {
            model: MotionModel::Similarity,
            levels: 3,
            max_iterations: 50,
            tolerance: 1e-3,
            max_samples: 1 << 22,
        }
    }
}

/// The result of an ECC refinement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EccResult {
    /// Reference → frame transform.
    pub transform: Transform,
    /// The correlation coefficient at full resolution (−1 to 1).
    pub correlation: f64,
    /// Iterations used at full resolution.
    pub iterations: usize,
}

/// A Gaussian pyramid of a lightly smoothed plane. Level `l` has pixel
/// coordinates `x / 2^l` of level 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Pyramid {
    levels: Vec<Plane>,
}

impl Pyramid {
    /// Builds the pyramid down to about 32 pixels on the short side.
    #[must_use]
    pub fn new(plane: &Plane) -> Self {
        // Smoothing keeps the linearization valid on fine structures (thin
        // hairs) and suppresses noise.
        let mut levels = vec![plane.smoothed()];
        while let Some(last) = levels.last().filter(|l| l.width.min(l.height) >= 64) {
            let next = last.downsample();
            levels.push(next);
        }
        Self { levels }
    }

    /// The number of levels.
    #[must_use]
    pub fn len(&self) -> usize {
        self.levels.len()
    }

    /// Always false: a pyramid has at least its base level.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// One level (0 = full resolution).
    #[must_use]
    pub fn level(&self, level: usize) -> &Plane {
        &self.levels[level]
    }

    /// The finest level whose longer side is at most `size` pixels (the
    /// coarsest level if none is that small).
    #[must_use]
    pub fn level_for(&self, size: usize) -> usize {
        self.levels
            .iter()
            .position(|l| l.width.max(l.height) <= size)
            .unwrap_or(self.levels.len() - 1)
    }
}

/// A parametric warp in coordinates centered on the image.
pub(crate) trait Warp: Sync {
    /// Number of parameters.
    fn count(&self) -> usize;
    /// Where `point` lands with parameters `p`.
    fn point(&self, p: &Parameters, point: (f64, f64)) -> (f64, f64);
    /// Derivatives of the warped point with respect to each parameter.
    fn jacobian(&self, p: &Parameters, point: (f64, f64), out: &mut [(f64, f64); MAX_PARAMETERS]);
}

/// The matrix models; translation keeps the linear part it started with.
struct Matrix {
    model: MotionModel,
    linear: [[f64; 2]; 2],
}

impl Matrix {
    fn new(model: MotionModel, start: &Transform) -> Self {
        let m = &start.0;
        Self {
            model,
            linear: [[m[0][0], m[0][1]], [m[1][0], m[1][1]]],
        }
    }

    fn parameters(&self, t: &Transform) -> Parameters {
        let m = &t.0;
        let mut p = [0.0; MAX_PARAMETERS];
        let values: &[f64] = match self.model {
            MotionModel::Translation => &[m[0][2], m[1][2]],
            MotionModel::Similarity => &[
                f64::midpoint(m[0][0], m[1][1]),
                f64::midpoint(m[1][0], -m[0][1]),
                m[0][2],
                m[1][2],
            ],
            MotionModel::Affine => &[m[0][0], m[0][1], m[0][2], m[1][0], m[1][1], m[1][2]],
            MotionModel::Homography => &[
                m[0][0], m[0][1], m[0][2], m[1][0], m[1][1], m[1][2], m[2][0], m[2][1],
            ],
        };
        p[..values.len()].copy_from_slice(values);
        p
    }

    fn transform(&self, p: &Parameters) -> Transform {
        let k = &self.linear;
        Transform(match self.model {
            MotionModel::Translation => [
                [k[0][0], k[0][1], p[0]],
                [k[1][0], k[1][1], p[1]],
                [0.0, 0.0, 1.0],
            ],
            MotionModel::Similarity => [[p[0], -p[1], p[2]], [p[1], p[0], p[3]], [0.0, 0.0, 1.0]],
            MotionModel::Affine => [[p[0], p[1], p[2]], [p[3], p[4], p[5]], [0.0, 0.0, 1.0]],
            MotionModel::Homography => [[p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], 1.0]],
        })
    }
}

impl Warp for Matrix {
    fn count(&self) -> usize {
        match self.model {
            MotionModel::Translation => 2,
            MotionModel::Similarity => 4,
            MotionModel::Affine => 6,
            MotionModel::Homography => 8,
        }
    }

    fn point(&self, p: &Parameters, (x, y): (f64, f64)) -> (f64, f64) {
        let k = &self.linear;
        match self.model {
            MotionModel::Translation => (
                k[0][0] * x + k[0][1] * y + p[0],
                k[1][0] * x + k[1][1] * y + p[1],
            ),
            MotionModel::Similarity => (p[0] * x - p[1] * y + p[2], p[1] * x + p[0] * y + p[3]),
            MotionModel::Affine => (p[0] * x + p[1] * y + p[2], p[3] * x + p[4] * y + p[5]),
            MotionModel::Homography => {
                let w = p[6] * x + p[7] * y + 1.0;
                (
                    (p[0] * x + p[1] * y + p[2]) / w,
                    (p[3] * x + p[4] * y + p[5]) / w,
                )
            }
        }
    }

    fn jacobian(&self, p: &Parameters, (x, y): (f64, f64), out: &mut [(f64, f64); MAX_PARAMETERS]) {
        match self.model {
            MotionModel::Translation => {
                out[0] = (1.0, 0.0);
                out[1] = (0.0, 1.0);
            }
            MotionModel::Similarity => {
                out[0] = (x, y);
                out[1] = (-y, x);
                out[2] = (1.0, 0.0);
                out[3] = (0.0, 1.0);
            }
            MotionModel::Affine => {
                out[0] = (x, 0.0);
                out[1] = (y, 0.0);
                out[2] = (1.0, 0.0);
                out[3] = (0.0, x);
                out[4] = (0.0, y);
                out[5] = (0.0, 1.0);
            }
            MotionModel::Homography => {
                let w = p[6] * x + p[7] * y + 1.0;
                let (xp, yp) = self.point(p, (x, y));
                out[0] = (x / w, 0.0);
                out[1] = (y / w, 0.0);
                out[2] = (1.0 / w, 0.0);
                out[3] = (0.0, x / w);
                out[4] = (0.0, y / w);
                out[5] = (0.0, 1.0 / w);
                out[6] = (-xp * x / w, -yp * x / w);
                out[7] = (-xp * y / w, -yp * y / w);
            }
        }
    }
}

/// Solves `a · x = b` for the leading `n × n` block of a small system
/// (Gaussian elimination with partial pivoting). Returns `None` if the
/// system is singular.
pub(crate) fn solve<const N: usize>(
    mut a: [[f64; N]; N],
    mut b: [f64; N],
    n: usize,
) -> Option<[f64; N]> {
    for column in 0..n {
        let pivot =
            (column..n).max_by(|&i, &j| a[i][column].abs().total_cmp(&a[j][column].abs()))?;
        if a[pivot][column].abs() < 1e-12 {
            return None;
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        for row in column + 1..n {
            let factor = a[row][column] / a[column][column];
            for k in column..n {
                a[row][k] -= factor * a[column][k];
            }
            b[row] -= factor * b[column];
        }
    }
    let mut x = [0.0; N];
    for row in (0..n).rev() {
        let sum: f64 = (row + 1..n).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - sum) / a[row][row];
    }
    Some(x)
}

/// Bilinear sample without border checks (the caller keeps `x`, `y` inside).
#[inline]
pub(crate) fn bilinear(plane: &Plane, x: f64, y: f64) -> f64 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let i = fy as usize * plane.width + fx as usize;
    let d = &plane.data;
    let (a, b) = (f64::from(d[i]), f64::from(d[i + 1]));
    let (c, e) = (
        f64::from(d[i + plane.width]),
        f64::from(d[i + plane.width + 1]),
    );
    let top = a + (b - a) * tx;
    top + (c + (e - c) * tx - top) * ty
}

/// Raw sums of one ECC iteration.
#[derive(Clone, Copy)]
struct Sums {
    n: f64,
    t: f64,
    i: f64,
    tt: f64,
    ii: f64,
    ti: f64,
    g: Parameters,
    gt: Parameters,
    gi: Parameters,
    gg: [Parameters; MAX_PARAMETERS],
}

impl Sums {
    const ZERO: Self = Self {
        n: 0.0,
        t: 0.0,
        i: 0.0,
        tt: 0.0,
        ii: 0.0,
        ti: 0.0,
        g: [0.0; MAX_PARAMETERS],
        gt: [0.0; MAX_PARAMETERS],
        gi: [0.0; MAX_PARAMETERS],
        gg: [[0.0; MAX_PARAMETERS]; MAX_PARAMETERS],
    };

    fn add(mut self, other: &Self) -> Self {
        self.n += other.n;
        self.t += other.t;
        self.i += other.i;
        self.tt += other.tt;
        self.ii += other.ii;
        self.ti += other.ti;
        for a in 0..MAX_PARAMETERS {
            self.g[a] += other.g[a];
            self.gt[a] += other.gt[a];
            self.gi[a] += other.gi[a];
            for b in 0..MAX_PARAMETERS {
                self.gg[a][b] += other.gg[a][b];
            }
        }
        self
    }
}

/// Gathers the sums of one iteration over a grid of template pixels.
fn gather<W: Warp>(
    template: &Plane,
    image: &Plane,
    warp: &W,
    p: &Parameters,
    stride: usize,
) -> Sums {
    let count = warp.count();
    let (w, h) = (template.width, template.height);
    let (cx, cy) = ((w as f64 - 1.0) / 2.0, (h as f64 - 1.0) / 2.0);
    let (max_x, max_y) = (w as f64 - 2.0, h as f64 - 2.0);
    (0..h.div_ceil(stride))
        .into_par_iter()
        .fold(
            || Sums::ZERO,
            |mut s, row| {
                let y = row * stride;
                let mut jacobian = [(0.0, 0.0); MAX_PARAMETERS];
                for x in (0..w).step_by(stride) {
                    let point = (x as f64 - cx, y as f64 - cy);
                    let (qx, qy) = warp.point(p, point);
                    let (fx, fy) = (qx + cx, qy + cy);
                    // Room for the central differences on both sides.
                    if !(fx >= 1.0 && fy >= 1.0 && fx < max_x && fy < max_y) {
                        continue;
                    }
                    let value = bilinear(image, fx, fy);
                    let ix = (bilinear(image, fx + 1.0, fy) - bilinear(image, fx - 1.0, fy)) / 2.0;
                    let iy = (bilinear(image, fx, fy + 1.0) - bilinear(image, fx, fy - 1.0)) / 2.0;
                    warp.jacobian(p, point, &mut jacobian);
                    let t = f64::from(template.data[y * w + x]);
                    s.n += 1.0;
                    s.t += t;
                    s.i += value;
                    s.tt += t * t;
                    s.ii += value * value;
                    s.ti += t * value;
                    let mut g = [0.0; MAX_PARAMETERS];
                    for a in 0..count {
                        g[a] = ix * jacobian[a].0 + iy * jacobian[a].1;
                        s.g[a] += g[a];
                        s.gt[a] += g[a] * t;
                        s.gi[a] += g[a] * value;
                        for b in 0..=a {
                            s.gg[b][a] += g[a] * g[b];
                        }
                    }
                }
                s
            },
        )
        .reduce(|| Sums::ZERO, |a, b| a.add(&b))
}

/// The ECC update from the sums: the new parameters and the correlation of
/// the current ones. `None` if the system is singular or the overlap is
/// too small.
fn update<W: Warp>(warp: &W, p: &Parameters, s: &Sums) -> Option<(Parameters, f64)> {
    let count = warp.count();
    if s.n < (8 * count) as f64 {
        return None;
    }
    let n = s.n;
    // Zero-mean versions of all sums.
    let mut hessian = [[0.0; MAX_PARAMETERS]; MAX_PARAMETERS];
    let (mut g_t, mut g_i) = ([0.0; MAX_PARAMETERS], [0.0; MAX_PARAMETERS]);
    for a in 0..count {
        g_t[a] = s.gt[a] - s.g[a] * s.t / n;
        g_i[a] = s.gi[a] - s.g[a] * s.i / n;
        for b in a..count {
            hessian[a][b] = s.gg[a][b] - s.g[a] * s.g[b] / n;
            hessian[b][a] = hessian[a][b];
        }
    }
    let tt = s.tt - s.t * s.t / n;
    let ii = s.ii - s.i * s.i / n;
    let ti = s.ti - s.t * s.i / n;
    if tt <= 1e-12 || ii <= 1e-12 {
        return None;
    }
    let correlation = ti / (tt * ii).sqrt();
    let h_gi = solve(hessian, g_i, count)?;
    let h_gt = solve(hessian, g_t, count)?;
    let projected_i: f64 = (0..count).map(|a| g_i[a] * h_gi[a]).sum();
    let projected_t: f64 = (0..count).map(|a| g_t[a] * h_gi[a]).sum();
    let denominator = ti - projected_t;
    // ECC's closed-form scale λ; when it is undefined (poor overlap), a
    // Gauss-Newton step towards the energy-matched template is taken.
    let lambda = if denominator > 0.0 {
        (ii - projected_i) / denominator
    } else {
        (ii / tt).sqrt()
    };
    let mut next = *p;
    for a in 0..count {
        next[a] += lambda * h_gt[a] - h_gi[a];
    }
    Some((next, correlation))
}

/// Largest displacement of an image corner between two parameter vectors.
fn moved<W: Warp>(warp: &W, a: &Parameters, b: &Parameters, width: usize, height: usize) -> f64 {
    let (x, y) = ((width as f64 - 1.0) / 2.0, (height as f64 - 1.0) / 2.0);
    [(-x, -y), (x, -y), (-x, y), (x, y)]
        .iter()
        .map(|&corner| {
            let (ax, ay) = warp.point(a, corner);
            let (bx, by) = warp.point(b, corner);
            (ax - bx).hypot(ay - by)
        })
        .fold(0.0, f64::max)
}

/// Runs the ECC iteration on one level. Returns the correlation and the
/// iterations used, or `None` if it fails.
pub(crate) fn iterate<W: Warp>(
    template: &Plane,
    image: &Plane,
    warp: &W,
    p: &mut Parameters,
    max_iterations: usize,
    tolerance: f64,
    max_samples: usize,
) -> Option<(f64, usize)> {
    let pixels = template.width * template.height;
    let stride = ((pixels as f64 / max_samples.max(1) as f64).sqrt().ceil() as usize).max(1);
    let mut best = (*p, f64::NEG_INFINITY);
    for iteration in 1..=max_iterations {
        let sums = gather(template, image, warp, p, stride);
        let (next, correlation) = update(warp, p, &sums)?;
        if correlation > best.1 {
            best = (*p, correlation);
        }
        let step = moved(warp, p, &next, template.width, template.height);
        *p = next;
        if step < tolerance {
            return Some((correlation, iteration));
        }
    }
    // No convergence (oscillation in noise): keep the best evaluated state.
    *p = best.0;
    Some((best.1, max_iterations))
}

/// Translation from level pixel coordinates to coordinates centered on the level.
fn centering(plane: &Plane) -> (Transform, Transform) {
    let (cx, cy) = (
        (plane.width as f64 - 1.0) / 2.0,
        (plane.height as f64 - 1.0) / 2.0,
    );
    (
        Transform::translation(-cx, -cy),
        Transform::translation(cx, cy),
    )
}

/// Refines `initial` (reference → frame, full-resolution pixels) with ECC
/// from pyramid level `start` down to full resolution.
#[must_use]
pub fn refine_pyramids(
    reference: &Pyramid,
    frame: &Pyramid,
    initial: Transform,
    start: usize,
    options: &EccOptions,
) -> Option<EccResult> {
    refine_levels(reference, frame, initial, start, 0, options)
}

/// Refines `initial` with ECC on pyramid levels `start` down to `end`; the
/// correlation is that of level `end`.
#[must_use]
pub fn refine_levels(
    reference: &Pyramid,
    frame: &Pyramid,
    initial: Transform,
    start: usize,
    end: usize,
    options: &EccOptions,
) -> Option<EccResult> {
    let top = start.min(reference.len() - 1).min(frame.len() - 1);
    let mut current = initial;
    let mut last = (0.0, 0);
    for level in (end.min(top)..=top).rev() {
        let (template, image) = (reference.level(level), frame.level(level));
        let factor = f64::from(1u32 << level);
        let (to_center, from_center) = centering(template);
        let centered = to_center
            .then(&current.rescaled(1.0 / factor))
            .then(&from_center);
        let matrix = Matrix::new(options.model, &centered);
        let mut p = matrix.parameters(&centered);
        // In level pixels; finer levels refine further.
        let tolerance = options.tolerance * factor;
        last = iterate(
            template,
            image,
            &matrix,
            &mut p,
            options.max_iterations,
            tolerance,
            options.max_samples,
        )?;
        current = from_center
            .then(&matrix.transform(&p))
            .then(&to_center)
            .rescaled(factor);
    }
    Some(EccResult {
        transform: current,
        correlation: last.0,
        iterations: last.1,
    })
}

/// Refines `initial` (reference → frame, pixel coordinates) by ECC
/// maximization, coarse to fine. Returns `None` if the iteration fails
/// (featureless images, no overlap).
///
/// # Panics
///
/// If the planes differ in size.
#[must_use]
pub fn refine(
    reference: &Plane,
    frame: &Plane,
    initial: Transform,
    options: &EccOptions,
) -> Option<EccResult> {
    assert!(
        (reference.width, reference.height) == (frame.width, frame.height),
        "planes must have the same size"
    );
    refine_pyramids(
        &Pyramid::new(reference),
        &Pyramid::new(frame),
        initial,
        options.levels,
        options,
    )
}

#[cfg(test)]
mod tests {
    use stackwerk_lab::warp::{Similarity, warp};
    use stackwerk_lab::{SceneKind, render};

    use super::*;

    fn scene(width: usize, height: usize) -> stackwerk_core::Image {
        render(SceneKind::Hairs, width, height, 6).sharp
    }

    /// The reference → frame transform of a lab similarity.
    fn truth(similarity: &Similarity, width: usize, height: usize) -> Transform {
        let c = ((width as f64 - 1.0) / 2.0, (height as f64 - 1.0) / 2.0);
        Transform::similarity(
            similarity.rotation_degrees,
            similarity.scale,
            c,
            (similarity.dx, similarity.dy),
        )
    }

    #[test]
    fn recovers_similarity_transforms() {
        let image = scene(256, 192);
        let moved = Similarity {
            dx: 3.3,
            dy: -2.1,
            rotation_degrees: 0.8,
            scale: 1.015,
        };
        let reference = Plane::luminance(&image);
        let frame = Plane::luminance(&warp(&image, &moved, &[]));
        let result = refine(
            &reference,
            &frame,
            Transform::IDENTITY,
            &EccOptions::default(),
        )
        .unwrap();
        let error = result
            .transform
            .corner_distance(&truth(&moved, 256, 192), 256, 192);
        assert!(error < 0.02, "corner error {error}");
        assert!(result.correlation > 0.98, "{}", result.correlation);
        assert!(result.iterations >= 1);
    }

    #[test]
    fn every_model_fits_its_own_motion() {
        let image = scene(192, 160);
        let reference = Plane::luminance(&image);
        let shift = Similarity {
            dx: 2.4,
            dy: 1.7,
            ..Similarity::IDENTITY
        };
        let frame = Plane::luminance(&warp(&image, &shift, &[]));
        for model in [
            MotionModel::Translation,
            MotionModel::Similarity,
            MotionModel::Affine,
            MotionModel::Homography,
        ] {
            let options = EccOptions {
                model,
                ..EccOptions::default()
            };
            let result = refine(&reference, &frame, Transform::IDENTITY, &options).unwrap();
            let error = result
                .transform
                .corner_distance(&truth(&shift, 192, 160), 192, 160);
            assert!(error < 0.05, "{model:?}: {error}");
        }
    }

    #[test]
    fn homographies_follow_perspective() {
        let image = scene(192, 160);
        let reference = Plane::luminance(&image);
        let perspective = Transform([[1.0, 0.01, 1.0], [0.0, 1.0, -0.5], [2e-5, -1e-5, 1.0]]);
        let inverse = perspective.inverse().unwrap();
        let data = (0..192 * 160)
            .map(|i| {
                let (x, y) = inverse.apply((f64::from(i % 192), f64::from(i / 192)));
                reference.sample(x, y)
            })
            .collect();
        // frame(perspective(p)) = reference(p)
        let frame = Plane::new(192, 160, data);
        let options = EccOptions {
            model: MotionModel::Homography,
            ..EccOptions::default()
        };
        let result = refine(&reference, &frame, Transform::IDENTITY, &options).unwrap();
        let error = result.transform.corner_distance(&perspective, 192, 160);
        assert!(error < 0.1, "{error}");
    }

    #[test]
    fn ignores_brightness_and_contrast_changes() {
        let image = scene(192, 160);
        let moved = Similarity {
            dx: -1.2,
            dy: 0.6,
            rotation_degrees: -0.3,
            scale: 0.99,
        };
        let mut frame = Plane::luminance(&warp(&image, &moved, &[]));
        frame.data.iter_mut().for_each(|v| *v = *v * 1.4 + 0.05);
        let result = refine(
            &Plane::luminance(&image),
            &frame,
            Transform::IDENTITY,
            &EccOptions::default(),
        )
        .unwrap();
        assert!(
            result
                .transform
                .corner_distance(&truth(&moved, 192, 160), 192, 160)
                < 0.03
        );
    }

    #[test]
    fn subsampling_keeps_the_accuracy() {
        let image = scene(256, 192);
        let moved = Similarity {
            dx: 0.7,
            dy: -0.4,
            rotation_degrees: 0.2,
            scale: 1.004,
        };
        let reference = Plane::luminance(&image);
        let frame = Plane::luminance(&warp(&image, &moved, &[]));
        let options = EccOptions {
            max_samples: 10_000,
            ..EccOptions::default()
        };
        let result = refine(&reference, &frame, Transform::IDENTITY, &options).unwrap();
        let error = result
            .transform
            .corner_distance(&truth(&moved, 256, 192), 256, 192);
        assert!(error < 0.05, "{error}");
    }

    #[test]
    fn keeps_the_best_state_without_convergence() {
        let image = scene(128, 96);
        let reference = Plane::luminance(&image);
        let frame = Plane::luminance(&warp(
            &image,
            &Similarity {
                dx: 1.5,
                ..Similarity::IDENTITY
            },
            &[],
        ));
        let options = EccOptions {
            max_iterations: 2,
            tolerance: 0.0,
            levels: 0,
            ..EccOptions::default()
        };
        let result = refine(&reference, &frame, Transform::IDENTITY, &options).unwrap();
        assert_eq!(result.iterations, 2);
        assert!(result.correlation > 0.5);
    }

    #[test]
    fn failures() {
        let level0 = EccOptions {
            levels: 0,
            ..EccOptions::default()
        };
        let flat = Plane::new(80, 80, vec![0.5; 6400]);
        assert!(refine(&flat, &flat, Transform::IDENTITY, &EccOptions::default()).is_none());
        // No overlap at all.
        let image = Plane::luminance(&scene(80, 80));
        assert!(refine(&image, &image, Transform::translation(500.0, 0.0), &level0).is_none());
        // A vertical ramp cannot fix a horizontal shift.
        let ramp = Plane::new(80, 80, (0..6400).map(|i| (i / 80) as f32 / 80.0).collect());
        assert!(refine(&ramp, &ramp, Transform::IDENTITY, &level0).is_none());
        // A transform that throws everything to infinity.
        let degenerate = Transform([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.5, 0.5, 1.0]]);
        let options = EccOptions {
            model: MotionModel::Homography,
            ..level0
        };
        // A frame without detail against a textured reference.
        assert!(refine(&image, &flat, Transform::IDENTITY, &level0).is_none());
        assert!(refine(&image, &image, degenerate, &options).is_none());
    }

    #[test]
    fn inverted_images_take_the_fallback_step() {
        let image = Plane::luminance(&scene(96, 80));
        let inverted = Plane::new(96, 80, image.data.iter().map(|v| 1.0 - v).collect());
        let options = EccOptions {
            levels: 0,
            max_iterations: 1,
            ..EccOptions::default()
        };
        let result = refine(&image, &inverted, Transform::IDENTITY, &options).unwrap();
        assert!(result.correlation < 0.0);
    }

    #[test]
    fn pyramids() {
        let pyramid = Pyramid::new(&Plane::new(300, 200, vec![0.1; 60_000]));
        assert_eq!(pyramid.len(), 3);
        assert!(!pyramid.is_empty());
        assert_eq!((pyramid.level(2).width, pyramid.level(2).height), (75, 50));
        assert_eq!(pyramid.level_for(150), 1);
        assert_eq!(pyramid.level_for(10), 2);
        assert_eq!(pyramid.level_for(1000), 0);
    }

    #[test]
    fn solves_small_systems() {
        let x = solve([[2.0, 1.0], [1.0, 3.0]], [3.0, 5.0], 2).unwrap();
        assert!((x[0] - 0.8).abs() < 1e-12);
        assert!((x[1] - 1.4).abs() < 1e-12);
        assert_eq!(solve([[1.0, 2.0], [2.0, 4.0]], [1.0, 2.0], 2), None);
        assert_eq!(MotionModel::default(), MotionModel::Similarity);
    }

    #[test]
    #[should_panic(expected = "planes must have the same size")]
    fn sizes_must_match() {
        let _ = refine(
            &Plane::new(2, 2, vec![0.0; 4]),
            &Plane::new(2, 1, vec![0.0; 2]),
            Transform::IDENTITY,
            &EccOptions::default(),
        );
    }
}
