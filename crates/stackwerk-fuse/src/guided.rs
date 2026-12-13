//! The guided filter (K. He, J. Sun, X. Tang, "Guided image filtering",
//! IEEE PAMI 35(6), 2013): an edge-preserving smoothing of `p` that follows
//! the edges of a guide image `I`, built from box filters only.

use rayon::prelude::*;

use crate::filters::box_blur_owned;

/// Filters `p` with guide `guide` over windows of radius `radius`;
/// `epsilon` sets how strong an edge of the guide must be to be kept.
#[must_use]
pub fn guided_filter(
    guide: &[f32],
    p: &[f32],
    width: usize,
    height: usize,
    radius: usize,
    epsilon: f32,
) -> Vec<f32> {
    let mean = |data: Vec<f32>| box_blur_owned(data, width, height, radius);
    let product =
        |a: &[f32], b: &[f32]| -> Vec<f32> { a.par_iter().zip(b).map(|(x, y)| x * y).collect() };
    let mean_i = mean(guide.to_vec());
    let mut mean_p = mean(p.to_vec());
    // The local linear model q = a·I + b: a in place of the correlation of
    // I and p, b in place of the mean of p.
    let mut variance = mean(product(guide, guide));
    variance
        .par_iter_mut()
        .zip(&mean_i)
        .for_each(|(v, &m)| *v -= m * m);
    let mut a = mean(product(guide, p));
    (&mut a, &variance, &mean_i, &mean_p)
        .into_par_iter()
        .for_each(|(a, &variance, &mean_i, &mean_p)| {
            let covariance = *a - mean_i * mean_p;
            *a = covariance / (variance + epsilon);
        });
    drop(variance);
    (&mut mean_p, &a, &mean_i)
        .into_par_iter()
        .for_each(|(b, &a, &mean_i)| *b -= a * mean_i);
    drop(mean_i);
    let mut out = mean(a);
    let mean_b = mean(mean_p);
    (&mut out, guide, &mean_b)
        .into_par_iter()
        .for_each(|(q, &guide, &b)| *q = *q * guide + b);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_edges_of_the_guide_and_smooths_elsewhere() {
        // A step edge in the guide; p is the same step plus a spike.
        let guide: Vec<f32> = (0..32 * 8)
            .map(|i| if i % 32 < 16 { 0.0 } else { 1.0 })
            .collect();
        let mut p: Vec<f32> = guide.iter().map(|v| v * 4.0).collect();
        p[3 * 32 + 5] = 2.0;
        let q = guided_filter(&guide, &p, 32, 8, 3, 1e-4);
        assert!(q[3 * 32 + 14] < 0.2, "{}", q[3 * 32 + 14]);
        assert!(q[3 * 32 + 17] > 3.8, "{}", q[3 * 32 + 17]);
        assert!(q[3 * 32 + 5] < 0.5, "{}", q[3 * 32 + 5]);
    }
}
