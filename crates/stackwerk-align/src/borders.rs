//! Borders: after alignment a frame no longer covers the whole reference
//! area. These helpers find the area every frame covers and the outline of
//! each frame in reference coordinates.

use rayon::prelude::*;
use stackwerk_core::Rect;

use crate::transform::Transform;

/// Whether reference pixel `p` has data in a `width × height` frame.
#[must_use]
pub fn covers(transform: &Transform, p: (f64, f64), width: usize, height: usize) -> bool {
    let (x, y) = transform.apply(p);
    let eps = 1e-6;
    x >= -eps && y >= -eps && x <= width as f64 - 1.0 + eps && y <= height as f64 - 1.0 + eps
}

/// The outline of a frame in reference coordinates (its corners, clockwise
/// from the top left), or `None` if the transform cannot be inverted.
#[must_use]
pub fn outline(transform: &Transform, width: usize, height: usize) -> Option<[(f64, f64); 4]> {
    let inverse = transform.inverse()?;
    let (r, b) = (width as f64 - 1.0, height as f64 - 1.0);
    Some([(0.0, 0.0), (r, 0.0), (r, b), (0.0, b)].map(|corner| inverse.apply(corner)))
}

/// Which reference pixels every frame covers (row-major, `true` = covered).
#[must_use]
pub fn coverage_mask(transforms: &[Transform], width: usize, height: usize) -> Vec<bool> {
    let mut mask = vec![true; width * height];
    mask.par_chunks_mut(width.max(1))
        .enumerate()
        .for_each(|(y, row)| {
            for (x, value) in row.iter_mut().enumerate() {
                *value = transforms
                    .iter()
                    .all(|t| covers(t, (x as f64, y as f64), width, height));
            }
        });
    mask
}

/// The largest axis-aligned rectangle (found greedily) that every frame
/// covers, or `None` if there is none. Each frame covers a convex area, so a
/// rectangle is covered when its four corners are.
#[must_use]
pub fn common_area(transforms: &[Transform], width: usize, height: usize) -> Option<Rect> {
    if width == 0 || height == 0 {
        return None;
    }
    let fits = |[l, t, r, b]: [usize; 4]| {
        [(l, t), (r, t), (l, b), (r, b)].iter().all(|&(x, y)| {
            transforms
                .iter()
                .all(|tr| covers(tr, (x as f64, y as f64), width, height))
        })
    };
    // The smallest uniform inset that fits (insets are nested, so the
    // predicate is monotone).
    let inset = |d: usize| {
        [
            d,
            d,
            width - 1 - d.min(width - 1),
            height - 1 - d.min(height - 1),
        ]
    };
    let deepest = (width.min(height) - 1) / 2;
    if !fits(inset(deepest)) {
        return None;
    }
    let (mut lo, mut hi) = (0, deepest);
    while lo < hi {
        let mid = usize::midpoint(lo, hi);
        if fits(inset(mid)) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let mut sides = inset(lo);
    // Push each side outwards as far as it still fits.
    for _ in 0..2 {
        for side in 0..4 {
            let limit = match side {
                0 | 1 => 0,
                2 => width - 1,
                _ => height - 1,
            };
            let (mut good, mut bad) = (sides[side], limit);
            if good == bad {
                continue;
            }
            let candidate = |value: usize| {
                let mut s = sides;
                s[side] = value;
                fits(s)
            };
            if candidate(bad) {
                sides[side] = bad;
                continue;
            }
            while good.abs_diff(bad) > 1 {
                let mid = usize::midpoint(good, bad);
                if candidate(mid) {
                    good = mid;
                } else {
                    bad = mid;
                }
            }
            sides[side] = good;
        }
    }
    let [l, t, r, b] = sides;
    Some(Rect {
        x: l as isize,
        y: t as isize,
        width: r - l + 1,
        height: b - t + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_covers_everything() {
        let rect = common_area(&[Transform::IDENTITY], 40, 30).unwrap();
        assert_eq!(
            rect,
            Rect {
                x: 0,
                y: 0,
                width: 40,
                height: 30
            }
        );
        assert_eq!(common_area(&[], 0, 30), None);
        assert_eq!(common_area(&[], 30, 0), None);
    }

    #[test]
    fn shifts_cut_their_side() {
        // Frame data lies 3 px further right: the reference's right edge is lost.
        let shifts = [
            Transform::translation(3.0, 0.0),
            Transform::translation(0.0, -2.0),
        ];
        let rect = common_area(&shifts, 40, 30).unwrap();
        assert_eq!(
            rect,
            Rect {
                x: 0,
                y: 2,
                width: 37,
                height: 28
            }
        );
    }

    #[test]
    fn rotations_and_scales_shrink_the_area() {
        let rotated = Transform::similarity(2.0, 0.98, (19.5, 14.5), (0.0, 0.0));
        let rect = common_area(&[rotated], 40, 30).unwrap();
        assert!(rect.width < 40);
        assert!(rect.height < 30);
        assert!(rect.width > 30);
        let corners = [
            (rect.x, rect.y),
            (
                rect.x + rect.width as isize - 1,
                rect.y + rect.height as isize - 1,
            ),
        ];
        for (x, y) in corners {
            assert!(covers(&rotated, (x as f64, y as f64), 40, 30));
        }
    }

    #[test]
    fn masks_show_the_covered_area() {
        let mask = coverage_mask(&[Transform::translation(1.0, 0.0)], 3, 2);
        assert_eq!(mask, vec![true, true, false, true, true, false]);
        assert_eq!(coverage_mask(&[], 0, 0), Vec::<bool>::new());
    }

    #[test]
    fn no_overlap_means_no_area() {
        assert_eq!(
            common_area(&[Transform::translation(100.0, 0.0)], 40, 30),
            None
        );
    }

    #[test]
    fn outlines_follow_the_inverse() {
        let shape = outline(&Transform::translation(2.0, 1.0), 10, 5).unwrap();
        assert_eq!(shape[0], (-2.0, -1.0));
        assert_eq!(shape[2], (7.0, 3.0));
        let singular = Transform([[0.0; 3], [0.0; 3], [0.0, 0.0, 1.0]]);
        assert_eq!(outline(&singular, 10, 5), None);
    }
}
