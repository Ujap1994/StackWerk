# Command-line tool

`stackwerk` is StackWerk's command-line tool for headless and batch work. It
describes image files, converts them between formats and color spaces and
measures decoding performance. The stacking commands (`align`, `stack`)
follow with the alignment and fusion engines.

## Installation

Download the archive for your system from the
[releases page](https://github.com/Ujap1994/StackWerk/releases):

| System                      | Archive                                                             |
| --------------------------- | ------------------------------------------------------------------- |
| Linux x64 / arm64           | `stackwerk-cli-<version>-linux-x64.tar.gz` / `…-linux-arm64.tar.gz` |
| macOS Apple Silicon / Intel | `stackwerk-cli-<version>-mac-arm64.tar.gz` / `…-mac-x64.tar.gz`     |
| Windows x64 / arm64         | `stackwerk-cli-<version>-win-x64.zip` / `…-win-arm64.zip`           |

Unpack it and move the `stackwerk` (or `stackwerk.exe`) binary into a folder
on your `PATH`.

## Usage

```text
stackwerk [OPTIONS] <COMMAND>
```

### Global options

| Option            | Effect                                                     |
| ----------------- | ---------------------------------------------------------- |
| `-h`, `--help`    | Show help (also after a command: `stackwerk info --help`). |
| `-V`, `--version` | Print the version, for example `stackwerk 0.1.0`.          |

### `stackwerk info [FILES]...`

Without files, shows information about the engine and this machine. With
files, describes each image: format, bit depth, size, color (embedded ICC
profile, assumed sRGB or linear Rec. 2020 for RAW files), the EXIF
orientation that was applied, and camera, lens and exposure for RAW files.

```console
$ stackwerk info frame-001.dng
frame-001.dng
  Format:      RAW (16 bit, 3 channels)
  Size:        6000 × 4000
  Color:       linear Rec. 2020
  Orientation: 1 (applied)
  Camera:      Brand Body
  Lens:        105mm Macro
  Exposure:    1/250 s · f/8 · ISO 100 · 105 mm
```

With `--json`, the descriptions are printed as a JSON array.

Engine information looks like this:

```console
$ stackwerk info
StackWerk Engine 0.1.0
Platform: linux-x86_64
Threads:  16
Build:    release
```

With `--json` the engine information is printed as JSON, for scripts:

```console
$ stackwerk info --json
{
  "arch": "x86_64",
  "debug": false,
  "name": "StackWerk Engine",
  "os": "linux",
  "threads": 16,
  "version": "0.1.0"
}
```

### `stackwerk convert <INPUT> <OUTPUT>`

Reads an image (TIFF, JPEG, PNG, WebP, RAW or DNG), converts it through
StackWerk's linear working space and writes it. The output format follows the
file extension (`.tif`, `.png`, `.jpg`, `.dng`) unless `--format` is given.
Descriptive metadata of the input is kept; the result is always upright.

| Option             | Values (default first)                                                               | Effect                                                                                      |
| ------------------ | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------- |
| `--format`         | `tiff`, `png`, `jpeg`, `dng`                                                         | Output format (otherwise from the extension).                                               |
| `--depth`          | `16`, `8`, `32`                                                                      | Bits per sample; `32` is floating point (TIFF and DNG).                                     |
| `--compression`    | `deflate`, `lzw`, `none`                                                             | TIFF compression.                                                                           |
| `--quality`        | `95` (1–100)                                                                         | JPEG quality.                                                                               |
| `--subsampling`    | `444`, `422`, `420`                                                                  | JPEG chroma subsampling.                                                                    |
| `--color-space`    | `srgb`, `display-p3`, `adobe-rgb-compatible`, `prophoto`, `linear-rec2020`, `source` | Output color space; `source` keeps the input's ICC profile. DNG is always linear Rec. 2020. |
| `--strip-personal` | —                                                                                    | Removes GPS position, serial numbers and owner names.                                       |
| `--demosaic`       | `ahd`, `linear`, `vng`, `ppg`, `dcb`, `dht`, `aahd`                                  | Demosaicing of RAW input.                                                                   |
| `--half-size`      | —                                                                                    | Decodes RAW input at half size (fast).                                                      |

```console
$ stackwerk convert frame-001.ARW frame-001.tif --depth 16 --color-space prophoto
Wrote frame-001.tif (7028 × 4688, Tiff { depth: Uint16, compression: Deflate })
```

### `stackwerk align <INPUTS>... [--output <DIR>]`

Aligns the frames of a focus stack and writes them as TIFF files, one per
frame, named by their position in focus order (`001-<name>.tif`, …). Without
`--output` only the summary (and the optional report and mask) is made.

The frames are read three times, one after the other, so memory stays at a few
frames whatever the stack size:

1. **Order.** A quick pass (RAW files at half size) measures where each frame
   is sharp. Frames are sorted by the recorded focus distance (EXIF
   `SubjectDistance`) when every frame has one; otherwise the given order is
   kept unless the sharpness progression clearly contradicts it.
2. **Alignment.** Starting at the reference frame, every frame is aligned to
   its neighbor and, when that is reliable, directly to the reference, which
   stops drift over long stacks. Each frame gets a coarse estimate (phase
   correlation, plus rotation and scale from the Fourier–Mellin transform) and
   a sub-pixel refinement (enhanced correlation coefficient, coarse to fine).
   Exposure differences (flicker) and lateral chromatic aberration are
   measured as well.
3. **Resampling.** Every frame is resampled into the reference geometry with
   exposure and chromatic aberration corrected, then cropped, filled or left
   as it is at the borders.

| Option                      | Values (default first)                                                               | Effect                                                                                            |
| --------------------------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------- |
| `--output`, `-o`            | directory                                                                            | Where the aligned frames go (created if needed).                                                  |
| `--model`                   | `similarity`, `translation`, `affine`, `homography`                                  | How frames may move. Similarity (shift, rotation, scale) covers focus breathing.                  |
| `--reference`               | `middle`, `sharpest`, `first`, `last`                                                | The frame the others are aligned to.                                                              |
| `--order`                   | `auto`, `given`, `reversed`                                                          | Frame order.                                                                                      |
| `--manual-order`            | positions, for example `3,1,2`                                                       | Explicit order of the inputs (counting from 1); overrides `--order`.                              |
| `--strategy`                | `auto`, `chained`, `direct`                                                          | Align to the neighbor, straight to the reference, or choose per frame.                            |
| `--borders`                 | `crop`, `fill`, `keep`                                                               | Crop to the area every frame covers, fill missing borders from the neighbor, or leave them black. |
| `--interpolation`           | `bicubic`, `lanczos3`, `bilinear`                                                    | Resampling kernel.                                                                                |
| `--no-exposure`             | —                                                                                    | Keeps exposure differences.                                                                       |
| `--no-chromatic-aberration` | —                                                                                    | Keeps lateral chromatic aberration.                                                               |
| `--depth`                   | `16`, `8`, `32`                                                                      | Bits per sample of the TIFF files; `32` is floating point.                                        |
| `--compression`             | `deflate`, `lzw`, `none`                                                             | TIFF compression.                                                                                 |
| `--color-space`             | `srgb`, `display-p3`, `adobe-rgb-compatible`, `prophoto`, `linear-rec2020`, `source` | Output color space.                                                                               |
| `--strip-personal`          | —                                                                                    | Removes GPS position, serial numbers and owner names.                                             |
| `--report`                  | file                                                                                 | Writes the alignment report as JSON (see below).                                                  |
| `--mask`                    | file                                                                                 | Writes a PNG of the area every frame covers (white) and the borders some frame misses (black).    |
| `--demosaic`, `--half-size` | as for `convert`                                                                     | RAW decoding.                                                                                     |

```console
$ stackwerk align ~/Pictures/StackWerk\ Demo/*.tif --output aligned --report report.json
Order: as given · reference: frame-07.tif (7 of 12)
   1  direct    shift   +0.41   -1.12 px  rotation +0.032°  scale 0.9901  correlation 0.912  frame-01.tif
   …
   7  reference shift   +0.00   +0.00 px  rotation +0.000°  scale 1.0000  correlation 1.000  frame-07.tif
   …
Common area: 1902 × 1068 at (9, 6)
Wrote aligned/001-frame-01.tif
…
```

The summary and the report list for every frame how it was aligned
(`reference`, `direct`, `chained`, or `coarse` when the refinement failed), the
correlation with the frame it was aligned to, the shift at the image center,
rotation and scale, and flags worth checking:

| Flag             | Meaning                                                            |
| ---------------- | ------------------------------------------------------------------ |
| `failed`         | Only the coarse estimate is available.                             |
| `low-confidence` | Little agreement with the frame it was aligned to.                 |
| `jump`           | A sudden change of position: was the camera bumped?                |
| `local-motion`   | Part of the picture changed between neighbors: did something move? |

The JSON report has the same facts plus the full transform matrix, the
exposure gain and offset per channel, the chromatic aberration coefficients and
the common area:

```json
{
  "width": 1920,
  "height": 1080,
  "order": { "source": "as given", "reversed": false },
  "reference": "frame-07.tif",
  "crop": { "x": 9, "y": 6, "width": 1902, "height": 1068 },
  "frames": [
    {
      "position": 1,
      "file": "frame-01.tif",
      "method": "direct",
      "correlation": 0.912,
      "residual": 0.42,
      "shift": [0.41, -1.12],
      "rotation": 0.032,
      "scale": 0.9901,
      "matrix": [
        [0.99, -0.0006, 9.9],
        [0.0006, 0.99, 4.3],
        [0, 0, 1]
      ],
      "exposure": [{ "gain": 1.012, "offset": 0 }],
      "chromaticAberration": { "red": { "a": 0.0005, "b": 0 }, "blue": { "a": -0.0005, "b": 0 } },
      "flags": []
    }
  ]
}
```

### `stackwerk stack <INPUTS>... --output <FILE>`

Aligns the frames (exactly as `stackwerk align`) and fuses them into one image
that is sharp everywhere. The format of the result follows the file extension
(`.tif`, `.png`, `.jpg`, `.dng`) unless `--format` is given; it is cropped to
the area every frame covers unless `--keep-borders` is given. Frames are read
one after the other — the Depth Map method reads them twice — so memory stays
at the size of a few frames.

| Method     | How it works                                                                                                  | Best for                                                    |
| ---------- | ------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| `pyramid`  | Laplacian pyramid: at every scale the detail with the most local contrast wins (default).                     | Hairs, antennae, bristles and other fine overlapping detail |
| `depthmap` | Finds the sharpest frame per pixel, smooths that depth map along the subject's edges, blends the two nearest. | Continuous surfaces: minerals, textures, products           |
| `weighted` | Every frame contributes with a smooth weight that grows steeply with its sharpness.                           | Soft subjects such as flowers                               |

| Option                                 | Values (default first)                      | Effect                                                                                                                                |
| -------------------------------------- | ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `--output`, `-o`                       | file                                        | The result.                                                                                                                           |
| `--preset`                             | `insects`, `minerals`, `flowers`, `product` | Method and settings for a kind of subject (see below).                                                                                |
| `--method`                             | `pyramid`, `depthmap`, `weighted`           | Fusion method; overrides the preset's.                                                                                                |
| `--smoothing`                          | pixels                                      | Smoothing of the weights or of the depth map; overrides the preset.                                                                   |
| `--radius`                             | pixels                                      | Radius of the depth map's edge-preserving filter; overrides the preset.                                                               |
| `--depth-map`                          | file (`.png` or `.tif`)                     | Also writes the depth map as 16-bit gray: 0 is the first frame, white the last.                                                       |
| `--keep-borders`                       | —                                           | Keeps the borders not every frame covers instead of cropping them.                                                                    |
| `--format`, `--depth`, `--compression` | as for `convert`                            | Output format and encoding.                                                                                                           |
| `--quality`, `--subsampling`           | as for `convert`                            | JPEG settings.                                                                                                                        |
| `--color-space`, `--strip-personal`    | as for `convert`                            | Output color space and metadata.                                                                                                      |
| alignment options                      | as for `align`                              | `--model`, `--reference`, `--order`, `--manual-order`, `--strategy`, `--interpolation`, `--no-exposure`, `--no-chromatic-aberration`. |
| `--demosaic`, `--half-size`            | as for `convert`                            | RAW decoding.                                                                                                                         |

| Preset     | Method     | Settings                                       |
| ---------- | ---------- | ---------------------------------------------- |
| `insects`  | `pyramid`  | Standard                                       |
| `minerals` | `depthmap` | Standard                                       |
| `flowers`  | `weighted` | Softer weights (smoothing 3 px, exponent 3)    |
| `product`  | `depthmap` | Calmer depth map (smoothing 2 px, radius 4 px) |

```console
$ stackwerk stack ~/Pictures/StackWerk\ Demo/*.tif --preset insects -o result.tif --depth-map depth.png
Order: as given · reference: frame-07.tif (7 of 12)
…
Wrote result.tif (1902 × 1068, pyramid of 12 frames)
Wrote depth.png
```

Sharpness is measured with the energy of the Laplacian of Gaussian, which
found the sharpest frame most reliably on the synthetic test scenes; the
measure ignores the noise level of each frame and clipped highlights, so
blurred frames do not contribute their noise.

### `stackwerk demo <DIRECTORY>`

Writes the synthetic demo stack: frames of a procedural scene (thin hairs in
front of a textured background) with realistic defocus, focus breathing,
small shifts, brightness flicker and sensor noise, as 16-bit TIFF files named
`StackWerk Demo 01.tif`, … It contains no photograph and is meant for trying
StackWerk and for tests. Options: `--frames` (default 12), `--width` (1600)
and `--height` (1000).

### `stackwerk benchmark decode <PATHS>...`

Decodes every image in the given folders or files and reports the time and
peak memory for each, plus totals. Accepts `--json`, `--demosaic` and
`--half-size`.

```console
$ stackwerk benchmark decode "My Stack"
DSC00351.ARW                  7028 × 4688    0.912 s    765.2 MB
…
60 files in 54.80 s (0.913 s per file), peak memory 765.2 MB
```

## Exit codes

| Code | Meaning                                                                            |
| ---- | ---------------------------------------------------------------------------------- |
| 0    | Success (also for `--help` and `--version`).                                       |
| 1    | The command failed, for example because its output could not be written.           |
| 2    | Invalid usage: unknown command or option. The reason is printed to standard error. |
