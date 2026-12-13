//! Property tests: random transforms (from a fixed seed) must be recovered,
//! and the transform algebra must hold for any of them.

#![allow(
    clippy::cast_precision_loss,
    clippy::unwrap_used,
    clippy::many_single_char_names
)]

use stackwerk_align::{EccOptions, MotionModel, Plane, Transform, coarse_estimate, refine};
use stackwerk_lab::warp::warp;
use stackwerk_lab::{Rng, SceneKind, Similarity, render};

const WIDTH: usize = 256;
const HEIGHT: usize = 192;

fn random_similarity(rng: &mut Rng) -> Similarity {
    Similarity {
        dx: rng.range(-6.0, 6.0),
        dy: rng.range(-6.0, 6.0),
        rotation_degrees: rng.range(-2.0, 2.0),
        scale: rng.range(0.97, 1.03),
    }
}

fn transform_of(s: &Similarity) -> Transform {
    Transform::similarity(
        s.rotation_degrees,
        s.scale,
        ((WIDTH as f64 - 1.0) / 2.0, (HEIGHT as f64 - 1.0) / 2.0),
        (s.dx, s.dy),
    )
}

#[test]
fn random_motions_are_recovered() {
    let mut rng = Rng::new(42);
    for case in 0..12 {
        let scene = render(SceneKind::Hairs, WIDTH, HEIGHT, case).sharp;
        let motion = random_similarity(&mut rng);
        let reference = Plane::luminance(&scene);
        let frame = Plane::luminance(&warp(&scene, &motion, &[]));
        let coarse = coarse_estimate(&reference, &frame, MotionModel::Similarity);
        let result = refine(&reference, &frame, coarse.transform, &EccOptions::default()).unwrap();
        let error = result
            .transform
            .corner_distance(&transform_of(&motion), WIDTH, HEIGHT);
        assert!(
            error < 0.03,
            "case {case}: {motion:?} → corner error {error}"
        );
    }
}

#[test]
fn transform_algebra_holds() {
    let mut rng = Rng::new(7);
    for _ in 0..200 {
        let a = transform_of(&random_similarity(&mut rng));
        let b = Transform([
            [
                rng.range(0.9, 1.1),
                rng.range(-0.1, 0.1),
                rng.range(-9.0, 9.0),
            ],
            [
                rng.range(-0.1, 0.1),
                rng.range(0.9, 1.1),
                rng.range(-9.0, 9.0),
            ],
            [rng.range(-1e-4, 1e-4), rng.range(-1e-4, 1e-4), 1.0],
        ]);
        let p = (rng.range(0.0, 255.0), rng.range(0.0, 191.0));
        let close = |u: (f64, f64), v: (f64, f64)| (u.0 - v.0).hypot(u.1 - v.1) < 1e-6;
        assert!(close(b.inverse().unwrap().apply(b.apply(p)), p));
        assert!(close(a.then(&b).apply(p), a.apply(b.apply(p))));
        assert!(close(
            a.then(&b).inverse().unwrap().apply(p),
            b.inverse().unwrap().then(&a.inverse().unwrap()).apply(p)
        ));
        let factor = rng.range(0.1, 4.0);
        assert!(close(
            b.rescaled(factor).apply((p.0 * factor, p.1 * factor)),
            {
                let (x, y) = b.apply(p);
                (x * factor, y * factor)
            }
        ));
        let (degrees, scale) = a.rotation_and_scale();
        assert!(degrees.abs() <= 2.0 + 1e-9 && (0.97..=1.03).contains(&scale));
    }
}
