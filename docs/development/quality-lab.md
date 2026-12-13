# Quality lab

Every alignment and fusion method in StackWerk is measured against **ground
truth**. The crate `stackwerk-lab` creates synthetic focus stacks whose
all-in-focus result and depth map are known exactly, and provides the
metrics the quality gates use (ROADMAP §6.3).

## Scenes

Each scene is procedural and identical on every machine for a given seed.
Depth runs from 0 (nearest) to 1 (farthest).

| Scene      | What it tests                                                                                                                                                |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `texture`  | Fine, multi-scale color texture on a tilted plane: continuous surfaces.                                                                                      |
| `hairs`    | Thin dark and bright hairs crossing at different depths in front of a textured background: overlapping fine structures, the hardest case for focus stacking. |
| `specular` | Glossy domes with highlights four times brighter than white: highlight handling.                                                                             |
| `gradient` | Smooth color gradients on a curved surface: noise and banding.                                                                                               |
| `edges`    | A high-contrast checkerboard far in front of a bright background: halos at depth discontinuities.                                                            |

## Stack generator

For each frame the focus plane moves from near to far. The generator then
applies, in this order:

1. **Defocus.** The thin-lens model makes the blur circle grow linearly with
   the distance between a point's depth and the focus plane; the blur is a
   Gaussian proportional to that circle. Every object of the scene (the
   background, each hair, each sphere) is cut into depth layers; a pixel
   belongs to the two layers around its depth with linear weights, so the
   blur changes smoothly with depth. The layers of one object add up without
   hiding each other — a continuous surface such as a slanted plane does not
   occlude itself, and its blurred image keeps its geometry. Separate objects
   are composited from far to near, so a blurred foreground spills over the
   background exactly where real lenses produce halos.
2. **Geometry.** Focus breathing (magnification changes with focus),
   sub-pixel shift and a small rotation, as a similarity transform about the
   image center. The true transform of every frame is returned.
3. **Lateral chromatic aberration.** Red is magnified and blue shrunk.
4. **Exposure flicker.** A random gain per frame.
5. **Sensor noise.** Poisson–Gaussian noise (shot noise plus read noise).

`StackConfig::ideal(n)` switches every distortion off except the focus
change, which isolates the fusion quality from the alignment quality.

## Metrics

| Metric             | Meaning                                                                                                                   |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------- |
| PSNR               | Peak signal-to-noise ratio in dB (peak 1.0).                                                                              |
| SSIM               | Structural similarity (11 × 11 Gaussian window), averaged over channels.                                                  |
| MS-SSIM            | Multi-scale SSIM on luminance, with up to five scales.                                                                    |
| Mean ΔE2000        | Average CIEDE2000 color difference (CIE L\*a\*b\*, D50).                                                                  |
| Halo               | Luminance error in a band around depth steps compared with the error elsewhere.                                           |
| Acutance           | Mean Sobel gradient of luminance: higher is sharper.                                                                      |
| Registration error | Largest corner displacement (pixels), rotation (degrees) and scale (percent) between an estimated and the true transform. |

The initial targets are in ROADMAP §6.3; once a method has a measured
baseline, its thresholds can only become stricter.

## Alignment accuracy

`crates/stackwerk-align/tests/accuracy.rs` aligns realistic synthetic stacks
(12 frames with defocus, breathing, shift, rotation, flicker, noise and
chromatic aberration) and compares every frame with its true transform:
translation at the image center, rotation and scale must stay within
0.05 px, 0.01° and 0.05 % (ROADMAP §6.3). Further tests cover each strategy
(chained, direct), strong noise and flicker (the exposure gain must be right
within 1 %) and lateral chromatic aberration.

The error of strongly defocused frames is limited by the detail they still
carry, not by a bias of the method: on the same stacks it falls from about
0.09–0.15 px at 256 × 192 pixels to 0.02–0.03 px at 960 × 720. The gates are
therefore measured at 960 × 720 — still about 50 times fewer pixels than a
frame of the reference camera. Without defocus the error is below 0.005 px.

Property tests (`tests/properties.rs`) recover random similarity transforms
from a fixed seed and check the transform algebra (composition, inverse,
rescaling) for hundreds of random transforms.

## Fusion quality

`crates/stackwerk-fuse/tests/quality.rs` fuses synthetic stacks (nine frames,
384 × 288, with and without sensor noise) of every scene type with all three
methods and compares the result with the all-in-focus ground truth: SSIM,
mean ΔE2000 and the halo ratio (luminance error near depth steps divided by
the error elsewhere). The measured values are recorded per scene, noise and
method as baselines that may only become stricter; texture scenes must in
addition meet ROADMAP §6.3 (SSIM ≥ 0.98, ΔE2000 ≤ 1.0). All three methods reach
SSIM 0.998 and ΔE2000 below 0.42 on noise-free texture scenes.

`tests/focus_selection.rs` chose the default focus measure: for each measure,
how often the sharpest frame lies within one frame of the true depth on noisy
stacks of four scene types. The energy of the Laplacian of Gaussian (0.809)
was best, ahead of Tenengrad and local variance (0.806) and the modified
Laplacian (0.698).

Thin hairs in front of a background are the hardest case for every method:
the background right next to a hair is hidden by the blurred hair in every
frame that shows the background sharp, so no frame holds it.
