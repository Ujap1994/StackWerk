//! Frame order and reference frame.
//!
//! Frames are ordered by the recorded focus distance when every frame has
//! one. Otherwise the progression of sharpness decides: each frame gets a
//! profile of where in the picture it is sharp, frames next to each other in
//! focus have similar profiles, and the order is the path through all frames
//! with the smallest total profile change (a seriation problem, solved with
//! nearest-neighbor tours and 2-opt improvement: G. A. Croes, "A method for
//! solving traveling-salesman problems", Operations Research 6(6), 1958).

use stackwerk_core::Image;

use crate::error::AlignError;
use crate::plane::Plane;

/// Tiles per side of the sharpness profile.
const GRID: usize = 8;
/// The given order is kept unless the best path is this much smoother.
const KEEP_GIVEN: f64 = 1.5;

/// What the ordering needs to know about one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSummary {
    /// Sharpness per tile (row-major `8 × 8` grid), invariant to exposure.
    pub sharpness: Vec<f64>,
    /// Mean sharpness of the frame.
    pub total: f64,
    /// Recorded focus distance in meters, if known.
    pub focus_distance: Option<f64>,
}

/// Measures the sharpness profile of a frame.
#[must_use]
pub fn summarize(image: &Image, focus_distance: Option<f64>) -> FrameSummary {
    let luminance = Plane::luminance(image);
    let small = luminance
        .shrink(Plane::factor_for(luminance.width, luminance.height, 512))
        .smoothed();
    // A band-pass (difference of two smoothings) measures detail while
    // ignoring most of the pixel noise.
    let coarse = small.smoothed().smoothed();
    let (w, h) = (small.width, small.height);
    let mut energy = vec![0.0; GRID * GRID];
    let mut brightness = vec![0.0; GRID * GRID];
    let mut counts = vec![0.0; GRID * GRID];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let tile = (y * GRID / h) * GRID + x * GRID / w;
            energy[tile] += f64::from(small.data[i] - coarse.data[i]).powi(2);
            brightness[tile] += f64::from(small.data[i]);
            counts[tile] += 1.0;
        }
    }
    let sharpness: Vec<f64> = (0..GRID * GRID)
        .map(|t| {
            if counts[t] == 0.0 {
                return 0.0;
            }
            let mean = brightness[t] / counts[t];
            energy[t] / counts[t] / (mean * mean + 1e-6)
        })
        .collect();
    let total = sharpness.iter().sum::<f64>() / sharpness.len() as f64;
    FrameSummary {
        sharpness,
        total,
        focus_distance,
    }
}

/// How the frame order is chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OrderMode {
    /// Focus distance, else sharpness progression; the given order is kept
    /// when it is consistent.
    #[default]
    Auto,
    /// The order the frames were given in.
    AsGiven,
    /// The given order reversed.
    Reversed,
    /// An explicit order of input indices.
    Manual(Vec<usize>),
}

/// Where the final order came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderSource {
    /// Sorted by recorded focus distance (near to far).
    FocusDistance,
    /// Reordered by the progression of sharpness.
    Sharpness,
    /// The given order (requested, or confirmed by the sharpness check).
    AsGiven,
    /// The given order reversed on request.
    Reversed,
    /// An explicit order.
    Manual,
}

/// The order frames are processed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameOrder {
    /// Input indices in focus order.
    pub order: Vec<usize>,
    /// How it was chosen.
    pub source: OrderSource,
    /// True when the frames were given far to near (by focus distance).
    pub reversed: bool,
}

/// Profile distance of two frames.
fn distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum()
}

/// Total profile change along a path.
fn path_cost(path: &[usize], d: &[Vec<f64>]) -> f64 {
    path.windows(2).map(|pair| d[pair[0]][pair[1]]).sum()
}

/// The open path through all frames with (approximately) the smallest cost.
fn seriate(d: &[Vec<f64>]) -> Vec<usize> {
    let n = d.len();
    let mut best: Option<(f64, Vec<usize>)> = None;
    for start in 0..n {
        let mut path = vec![start];
        let mut used = vec![false; n];
        used[start] = true;
        for _ in 1..n {
            let last = path[path.len() - 1];
            let next = (0..n)
                .filter(|&j| !used[j])
                .min_by(|&a, &b| d[last][a].total_cmp(&d[last][b]))
                .expect("an unused frame remains");
            used[next] = true;
            path.push(next);
        }
        // 2-opt: reverse segments while that shortens the path.
        let mut improved = true;
        while improved {
            improved = false;
            for i in 0..n - 1 {
                for j in i + 1..n {
                    let before = if i > 0 { d[path[i - 1]][path[i]] } else { 0.0 }
                        + if j + 1 < n {
                            d[path[j]][path[j + 1]]
                        } else {
                            0.0
                        };
                    let after = if i > 0 { d[path[i - 1]][path[j]] } else { 0.0 }
                        + if j + 1 < n {
                            d[path[i]][path[j + 1]]
                        } else {
                            0.0
                        };
                    if after + 1e-12 < before {
                        path[i..=j].reverse();
                        improved = true;
                    }
                }
            }
        }
        let cost = path_cost(&path, d);
        if best.as_ref().is_none_or(|(c, _)| cost < *c) {
            best = Some((cost, path));
        }
    }
    best.map_or_default(|(_, path)| path)
}

/// Pairs in increasing minus pairs in decreasing order.
fn concordance(values: &[f64]) -> isize {
    let mut score = 0;
    for i in 0..values.len() {
        for j in i + 1..values.len() {
            score += match values[i].total_cmp(&values[j]) {
                std::cmp::Ordering::Less => 1,
                std::cmp::Ordering::Greater => -1,
                std::cmp::Ordering::Equal => 0,
            };
        }
    }
    score
}

/// Orients a path to agree with the given order as far as possible.
fn orient(path: Vec<usize>) -> Vec<usize> {
    let positions: Vec<f64> = path.iter().map(|&i| i as f64).collect();
    if concordance(&positions) >= 0 {
        path
    } else {
        path.into_iter().rev().collect()
    }
}

/// Chooses the frame order.
///
/// # Errors
///
/// [`AlignError::InvalidOrder`] if a manual order is not a permutation of
/// the frames.
pub fn order_frames(
    summaries: &[FrameSummary],
    mode: &OrderMode,
) -> Result<FrameOrder, AlignError> {
    let n = summaries.len();
    let given: Vec<usize> = (0..n).collect();
    let order = |order, source| FrameOrder {
        order,
        source,
        reversed: false,
    };
    match mode {
        OrderMode::AsGiven => Ok(order(given, OrderSource::AsGiven)),
        OrderMode::Reversed => Ok(order(
            given.into_iter().rev().collect(),
            OrderSource::Reversed,
        )),
        OrderMode::Manual(manual) => {
            let mut sorted = manual.clone();
            sorted.sort_unstable();
            if sorted == given {
                Ok(order(manual.clone(), OrderSource::Manual))
            } else {
                Err(AlignError::InvalidOrder(format!(
                    "{manual:?} is not an order of {n} frames"
                )))
            }
        }
        OrderMode::Auto => {
            let distances: Option<Vec<f64>> = summaries.iter().map(|s| s.focus_distance).collect();
            if let Some(distances) =
                distances.filter(|d| d.iter().any(|&x| (x - d[0]).abs() > 1e-9))
            {
                let mut sorted = given;
                sorted.sort_by(|&a, &b| distances[a].total_cmp(&distances[b]));
                return Ok(FrameOrder {
                    order: sorted,
                    source: OrderSource::FocusDistance,
                    reversed: concordance(&distances) < 0,
                });
            }
            if n < 3 {
                return Ok(order(given, OrderSource::AsGiven));
            }
            // Each tile's log sharpness relative to its stack mean: frames far
            // out of focus on opposite sides still differ in how blurred each
            // tile is.
            let tiles = summaries[0].sharpness.len();
            let mut profiles: Vec<Vec<f64>> = summaries
                .iter()
                .map(|s| s.sharpness.iter().map(|v| (v + 1e-9).ln()).collect())
                .collect();
            for t in 0..tiles {
                let mean = profiles.iter().map(|p| p[t]).sum::<f64>() / n as f64;
                for profile in &mut profiles {
                    profile[t] -= mean;
                }
            }
            let d: Vec<Vec<f64>> = profiles
                .iter()
                .map(|a| profiles.iter().map(|b| distance(a, b)).collect())
                .collect();
            let best = seriate(&d);
            if path_cost(&given, &d) <= KEEP_GIVEN * path_cost(&best, &d) + 1e-12 {
                return Ok(order(given, OrderSource::AsGiven));
            }
            let path = orient(best);
            Ok(order(path, OrderSource::Sharpness))
        }
    }
}

/// Which frame the others are aligned to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReferenceChoice {
    /// The middle of the stack (smallest distances to both ends).
    #[default]
    Middle,
    /// The frame with the most detail.
    Sharpest,
    /// The first frame in focus order.
    First,
    /// The last frame in focus order.
    Last,
}

/// The position (in `order`) of the reference frame.
///
/// # Panics
///
/// If `order` is empty.
#[must_use]
pub fn reference_position(
    order: &FrameOrder,
    summaries: &[FrameSummary],
    choice: ReferenceChoice,
) -> usize {
    let n = order.order.len();
    assert!(n > 0, "a stack needs at least one frame");
    match choice {
        ReferenceChoice::Middle => n / 2,
        ReferenceChoice::First => 0,
        ReferenceChoice::Last => n - 1,
        ReferenceChoice::Sharpest => (0..n)
            .max_by(|&a, &b| {
                summaries[order.order[a]]
                    .total
                    .total_cmp(&summaries[order.order[b]].total)
            })
            .expect("non-empty"),
    }
}

#[cfg(test)]
mod tests {
    use stackwerk_lab::{SceneKind, StackConfig, generate, render};

    use super::*;

    fn stack(frames: usize) -> Vec<FrameSummary> {
        let truth = render(SceneKind::Texture, 160, 120, 4);
        let config = StackConfig {
            frames,
            photons: 0.0,
            read_noise: 0.0,
            ..StackConfig::ideal(frames)
        };
        generate(&truth, &config)
            .frames
            .iter()
            .map(|f| summarize(f, None))
            .collect()
    }

    #[test]
    fn keeps_a_consistent_order_and_repairs_a_shuffled_one() {
        let summaries = stack(8);
        let kept = order_frames(&summaries, &OrderMode::Auto).unwrap();
        assert_eq!(kept.order, (0..8).collect::<Vec<_>>());
        assert_eq!(kept.source, OrderSource::AsGiven);
        let shuffle = [3, 0, 6, 1, 7, 2, 5, 4];
        let shuffled: Vec<FrameSummary> = shuffle.iter().map(|&i| summaries[i].clone()).collect();
        let repaired = order_frames(&shuffled, &OrderMode::Auto).unwrap();
        assert_eq!(repaired.source, OrderSource::Sharpness);
        let restored: Vec<usize> = repaired.order.iter().map(|&i| shuffle[i]).collect();
        let forward: Vec<usize> = (0..8).collect();
        let backward: Vec<usize> = (0..8).rev().collect();
        assert!([forward, backward].contains(&restored), "{restored:?}");
    }

    #[test]
    fn sorts_by_focus_distance() {
        let mut summaries = stack(3);
        for (summary, distance) in summaries.iter_mut().zip([0.30, 0.20, 0.25]) {
            summary.focus_distance = Some(distance);
        }
        let order = order_frames(&summaries, &OrderMode::Auto).unwrap();
        assert_eq!(order.order, vec![1, 2, 0]);
        assert_eq!(order.source, OrderSource::FocusDistance);
        assert!(order.reversed);
        // Equal distances say nothing.
        for summary in &mut summaries {
            summary.focus_distance = Some(0.2);
        }
        assert_ne!(
            order_frames(&summaries, &OrderMode::Auto).unwrap().source,
            OrderSource::FocusDistance
        );
    }

    #[test]
    fn explicit_orders() {
        let summaries = stack(3);
        assert_eq!(
            order_frames(&summaries, &OrderMode::AsGiven).unwrap().order,
            vec![0, 1, 2]
        );
        let reversed = order_frames(&summaries, &OrderMode::Reversed).unwrap();
        assert_eq!(
            (reversed.order, reversed.source),
            (vec![2, 1, 0], OrderSource::Reversed)
        );
        let manual = order_frames(&summaries, &OrderMode::Manual(vec![1, 0, 2])).unwrap();
        assert_eq!(
            (manual.order, manual.source),
            (vec![1, 0, 2], OrderSource::Manual)
        );
        assert!(matches!(
            order_frames(&summaries, &OrderMode::Manual(vec![0, 0, 2])),
            Err(AlignError::InvalidOrder(_))
        ));
        assert_eq!(
            order_frames(&summaries[..2], &OrderMode::Auto)
                .unwrap()
                .source,
            OrderSource::AsGiven
        );
        assert_eq!(OrderMode::default(), OrderMode::Auto);
    }

    #[test]
    fn reference_choices() {
        let summaries = stack(5);
        let order = order_frames(&summaries, &OrderMode::AsGiven).unwrap();
        assert_eq!(
            reference_position(&order, &summaries, ReferenceChoice::Middle),
            2
        );
        assert_eq!(
            reference_position(&order, &summaries, ReferenceChoice::First),
            0
        );
        assert_eq!(
            reference_position(&order, &summaries, ReferenceChoice::Last),
            4
        );
        let sharpest = reference_position(&order, &summaries, ReferenceChoice::Sharpest);
        assert!(
            summaries
                .iter()
                .all(|s| s.total <= summaries[sharpest].total)
        );
        assert_eq!(ReferenceChoice::default(), ReferenceChoice::Middle);
    }

    #[test]
    fn helpers() {
        assert_eq!(concordance(&[1.0, 1.0]), 0);
        assert_eq!(orient(vec![2, 0, 1]), vec![1, 0, 2]);
        assert_eq!(orient(vec![0, 2, 1]), vec![0, 2, 1]);
        assert_eq!(seriate(&[]), Vec::<usize>::new());
        let flat = Image::from_planes(4, 4, vec![vec![0.0; 16]]).unwrap();
        assert!(summarize(&flat, None).total.abs() < 1e-12);
        // A tile without sharpness anywhere keeps a zero profile.
        let blank: Vec<FrameSummary> = (0..3).map(|_| summarize(&flat, None)).collect();
        assert_eq!(
            order_frames(&blank, &OrderMode::Auto).unwrap().order,
            vec![0, 1, 2]
        );
    }

    #[test]
    #[should_panic(expected = "at least one frame")]
    fn empty_orders_have_no_reference() {
        let order = FrameOrder {
            order: Vec::new(),
            source: OrderSource::AsGiven,
            reversed: false,
        };
        let _ = reference_position(&order, &[], ReferenceChoice::Middle);
    }
}
