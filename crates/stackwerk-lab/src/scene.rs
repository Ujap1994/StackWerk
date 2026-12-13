//! Ground-truth scenes: an all-in-focus image in linear light and a depth
//! map (0 = nearest, 1 = farthest). Every scene is procedural and
//! deterministic for a seed.

use stackwerk_core::Image;

use crate::rng::{Rng, mix};

/// Scene types, each stressing a different weakness of focus stacking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneKind {
    /// Fine color texture on a tilted plane: continuous surfaces.
    Texture,
    /// Thin hairs and bristles crossing at different depths in front of a
    /// textured background: overlapping fine structures.
    Hairs,
    /// Glossy domes with specular highlights brighter than white.
    Specular,
    /// Smooth color gradients on a curved surface: noise and banding.
    Gradient,
    /// High-contrast checkers far in front of a bright background: halos at
    /// depth discontinuities.
    Edges,
}

impl SceneKind {
    /// Every scene type.
    pub const ALL: [Self; 5] = [
        Self::Texture,
        Self::Hairs,
        Self::Specular,
        Self::Gradient,
        Self::Edges,
    ];

    /// A stable identifier.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Texture => "texture",
            Self::Hairs => "hairs",
            Self::Specular => "specular",
            Self::Gradient => "gradient",
            Self::Edges => "edges",
        }
    }
}

/// An all-in-focus image and its depth map.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundTruth {
    /// Linear Rec. 2020 RGB, sharp everywhere.
    pub sharp: Image,
    /// Depth per pixel, 0 (near) to 1 (far).
    pub depth: Vec<f32>,
    /// Object per pixel (0 = background). A continuous surface never hides
    /// parts of itself when defocused; only separate objects occlude.
    pub objects: Vec<u16>,
}

/// Smooth value noise in about 0..1 (bilinear interpolation of hashed lattice values).
fn value_noise(x: f32, y: f32, seed: u64) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let lattice = |dx: i64, dy: i64| {
        let key = (ix as i64 + dx).wrapping_mul(0x1F1F_1F1F)
            ^ (iy as i64 + dy).wrapping_mul(0x3C6E_F372)
            ^ seed as i64;
        (mix(key as u64) >> 40) as f32 / (1u64 << 24) as f32
    };
    // Smoothstep weights avoid visible lattice lines.
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let top = lattice(0, 0) * (1.0 - sx) + lattice(1, 0) * sx;
    let bottom = lattice(0, 1) * (1.0 - sx) + lattice(1, 1) * sx;
    top * (1.0 - sy) + bottom * sy
}

/// Fractal noise: octaves of value noise with halving amplitude.
fn texture(x: f32, y: f32, scale: f32, seed: u64) -> f32 {
    let mut sum = 0.0;
    let mut amplitude = 0.5;
    let mut frequency = 1.0 / scale;
    for octave in 0..4 {
        sum += amplitude * value_noise(x * frequency, y * frequency, seed.wrapping_add(octave));
        amplitude *= 0.5;
        frequency *= 2.0;
    }
    sum / 0.9375
}

struct Canvas {
    width: usize,
    height: usize,
    rgb: [Vec<f32>; 3],
    depth: Vec<f32>,
    objects: Vec<u16>,
}

impl Canvas {
    fn new(width: usize, height: usize) -> Self {
        let size = width * height;
        Self {
            width,
            height,
            rgb: [vec![0.0; size], vec![0.0; size], vec![0.0; size]],
            depth: vec![1.0; size],
            objects: vec![0; size],
        }
    }

    fn set(&mut self, i: usize, color: [f32; 3], depth: f32, object: u16) {
        for (plane, value) in self.rgb.iter_mut().zip(color) {
            plane[i] = value;
        }
        self.depth[i] = depth;
        self.objects[i] = object;
    }

    fn finish(self) -> GroundTruth {
        let [r, g, b] = self.rgb;
        GroundTruth {
            sharp: Image::from_planes(self.width, self.height, vec![r, g, b]).expect("valid size"),
            depth: self.depth,
            objects: self.objects,
        }
    }
}

/// A textured background plane at `depth` with a color tint.
fn background(canvas: &mut Canvas, depth: impl Fn(f32, f32) -> f32, scale: f32, seed: u64) {
    let (w, h) = (canvas.width, canvas.height);
    for i in 0..w * h {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        let color = [
            0.05 + 0.6 * texture(x, y, scale, seed),
            0.05 + 0.6 * texture(x, y, scale, seed + 11),
            0.05 + 0.5 * texture(x, y, scale, seed + 23),
        ];
        canvas.set(i, color, depth(x / w as f32, y / h as f32), 0);
    }
}

fn render_hairs(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width as f64, canvas.height as f64);
    for hair in 1..=12 {
        // A line through a random point with a random direction.
        let (px, py) = (rng.range(0.0, w), rng.range(0.0, h));
        let angle = rng.range(0.0, std::f64::consts::PI);
        let (dx, dy) = (angle.cos(), angle.sin());
        let half_width = rng.range(0.4, 1.3);
        let depth = rng.range(0.05, 0.7) as f32;
        let shade = rng.range(0.0, 1.0) as f32;
        let color = if shade < 0.5 {
            [0.02, 0.015, 0.01]
        } else {
            [0.9, 0.85, 0.7]
        };
        for i in 0..canvas.width * canvas.height {
            let (x, y) = ((i % canvas.width) as f64, (i / canvas.width) as f64);
            let distance = ((x - px) * dy - (y - py) * dx).abs();
            if distance <= half_width && depth < canvas.depth[i] {
                canvas.set(i, color, depth, hair);
            }
        }
    }
}

#[allow(clippy::many_single_char_names)] // geometry: x, y, r and center
fn render_specular(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width as f64, canvas.height as f64);
    let radius_limit = w.min(h) / 4.0;
    for sphere in 1..=4 {
        let (cx, cy) = (rng.range(0.0, w), rng.range(0.0, h));
        let radius = rng.range(radius_limit / 2.0, radius_limit);
        let base = [
            rng.range(0.1, 0.6) as f32,
            rng.range(0.1, 0.6) as f32,
            rng.range(0.1, 0.6) as f32,
        ];
        let front = rng.range(0.1, 0.4) as f32;
        for i in 0..canvas.width * canvas.height {
            let (x, y) = ((i % canvas.width) as f64, (i / canvas.width) as f64);
            let r = ((x - cx) / radius).hypot((y - cy) / radius);
            if r >= 1.0 {
                continue;
            }
            let height = (1.0 - r * r).sqrt() as f32;
            let depth = front + 0.2 * (1.0 - height);
            if depth < canvas.depth[i] {
                // Lambert shading plus a highlight up and left of the top.
                let highlight = (-(((x - cx) / radius + 0.35).powi(2)
                    + ((y - cy) / radius + 0.35).powi(2))
                    / 0.01)
                    .exp() as f32;
                let color = base.map(|c| c * (0.3 + 0.7 * height) + 4.0 * highlight);
                canvas.set(i, color, depth, sphere);
            }
        }
    }
}

fn render_edges(canvas: &mut Canvas) {
    let (w, h) = (canvas.width, canvas.height);
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        let inside = x >= w / 4 && x < 3 * w / 4 && y >= h / 4 && y < 3 * h / 4;
        if inside {
            let cell = (x / 6 + y / 6) % 2 == 0;
            let value = if cell { 0.02 } else { 0.95 };
            canvas.set(i, [value; 3], 0.1, 1);
        } else {
            canvas.set(i, [0.9, 0.88, 0.85], 0.95, 0);
        }
    }
}

/// Renders a scene at `width × height` pixels.
///
/// # Panics
///
/// If the size is zero.
#[must_use]
pub fn render(kind: SceneKind, width: usize, height: usize, seed: u64) -> GroundTruth {
    assert!(width > 0 && height > 0, "a scene needs at least one pixel");
    let mut canvas = Canvas::new(width, height);
    let mut rng = Rng::new(seed);
    match kind {
        SceneKind::Texture => background(&mut canvas, |x, _| 0.15 + 0.7 * x, 10.0, seed),
        SceneKind::Hairs => {
            background(&mut canvas, |_, _| 0.9, 16.0, seed);
            render_hairs(&mut canvas, &mut rng);
        }
        SceneKind::Specular => {
            background(&mut canvas, |_, y| 0.75 + 0.2 * y, 12.0, seed);
            for value in canvas.rgb.iter_mut().flatten() {
                *value *= 0.3;
            }
            render_specular(&mut canvas, &mut rng);
        }
        SceneKind::Gradient => {
            for i in 0..width * height {
                let (x, y) = (
                    (i % width) as f32 / width as f32,
                    (i / width) as f32 / height as f32,
                );
                let r2 = (x - 0.5).powi(2) + (y - 0.5).powi(2);
                let color = [0.2 + 0.6 * x, 0.15 + 0.5 * y, 0.6 - 0.4 * x * y];
                canvas.set(i, color, (0.2 + 1.2 * r2).min(1.0), 0);
            }
        }
        SceneKind::Edges => render_edges(&mut canvas),
    }
    canvas.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_are_deterministic_and_valid() {
        for kind in SceneKind::ALL {
            let a = render(kind, 48, 32, 5);
            assert_eq!(a, render(kind, 48, 32, 5), "{}", kind.id());
            assert_eq!(a.depth.len(), 48 * 32);
            assert!(
                a.depth.iter().all(|d| (0.0..=1.0).contains(d)),
                "{}",
                kind.id()
            );
            assert!(
                a.sharp
                    .planes()
                    .iter()
                    .flatten()
                    .all(|v| (0.0..f32::INFINITY).contains(v))
            );
        }
        assert_ne!(
            render(SceneKind::Texture, 16, 16, 1),
            render(SceneKind::Texture, 16, 16, 2)
        );
    }

    #[test]
    fn scenes_have_their_features() {
        let hairs = render(SceneKind::Hairs, 64, 48, 3);
        let near = hairs.depth.iter().filter(|&&d| d < 0.75).count();
        assert!((51..64 * 48 / 2).contains(&near), "{near}");
        let specular = render(SceneKind::Specular, 64, 48, 3);
        assert!(specular.sharp.plane(1).iter().any(|&v| v > 1.0));
        let edges = render(SceneKind::Edges, 64, 48, 3);
        assert_eq!(edges.depth[0], 0.95);
        assert_eq!(edges.depth[24 * 64 + 32], 0.1);
        let texture = render(SceneKind::Texture, 64, 8, 3);
        assert!(texture.depth[0] < texture.depth[63]);
        let gradient = render(SceneKind::Gradient, 32, 32, 0);
        assert!(gradient.depth[16 * 32 + 16] < gradient.depth[0]);
    }

    #[test]
    fn noise_stays_in_range() {
        for i in 0..1000 {
            let v = texture(i as f32 * 0.37, i as f32 * 0.71, 3.0, 9);
            assert!((0.0..=1.0).contains(&v), "{v}");
        }
        assert_eq!(
            SceneKind::ALL.map(SceneKind::id),
            ["texture", "hairs", "specular", "gradient", "edges"]
        );
    }

    #[test]
    #[should_panic(expected = "a scene needs at least one pixel")]
    fn empty_scenes_panic() {
        let _ = render(SceneKind::Edges, 0, 4, 0);
    }

    #[test]
    #[should_panic(expected = "a scene needs at least one pixel")]
    fn flat_scenes_panic() {
        let _ = render(SceneKind::Edges, 4, 0, 0);
    }
}
