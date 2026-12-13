//! The guided filter (K. He, J. Sun, X. Tang, "Guided image filtering",
//! IEEE PAMI 35(6), 2013): an edge-preserving smoothing of `p` that follows
//! the edges of a guide image `I`, built from box filters only.

use crate::filters::box_blur;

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
    let mean = |data: &[f32]| box_blur(data, width, height, radius);
    let product = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).collect::<Vec<f32>>();
    let mean_i = mean(guide);
    let mean_p = mean(p);
    let corr_ii = mean(&product(guide, guide));
    let corr_ip = mean(&product(guide, p));
    let mut a = vec![0.0f32; guide.len()];
    let mut b = vec![0.0f32; guide.len()];
    for i in 0..guide.len() {
        let variance = corr_ii[i] - mean_i[i] * mean_i[i];
        let covariance = corr_ip[i] - mean_i[i] * mean_p[i];
        a[i] = covariance / (variance + epsilon);
        b[i] = mean_p[i] - a[i] * mean_i[i];
    }
    let (mean_a, mean_b) = (mean(&a), mean(&b));
    (0..guide.len())
        .map(|i| mean_a[i] * guide[i] + mean_b[i])
        .collect()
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
