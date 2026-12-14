# Changelog

All notable changes to StackWerk are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Appearance settings: dark (now the default), light or the system's
  appearance, and an accent color (amber, blue, green, violet or rose).
- Settings for the memory StackWerk may use while stacking (automatic: a
  quarter of the computer's memory) and the folder for its scratch files.
- The export dialog starts with the choices of the last export.
- Resizable frame list and fusion panel: drag the borders or use the
  keyboard; StackWerk remembers the widths.
- A sharpness curve above the frame list and a sharpness value for every
  frame, to spot blurred frames and empty ends of a stack.
- **Contributions** in the viewer: a map of the frame in best focus at each
  point of the result, with the frame's name under the pointer, a click to
  select it, adjustable opacity, and each frame's share of the picture in
  the frame list. The engine has a new `result.depth` job for it.
- A pixel-accurate viewer: 100 % is one result pixel per screen pixel, also
  on high-density displays; zoom up to 1600 %, with uncompressed detail from
  100 % and sharp pixel squares above it.
- **Loupe**: the actual pixels under the pointer in a round magnifier.
- A histogram of the full result (red, green, blue and brightness in sRGB)
  and **Show clipping**, which marks clipped highlights in red and clipped
  shadows in blue, measured on every pixel (new `result.histogram` job and
  `lossless` and `clipping` options for `result.tile`).
- **Render all methods** and a **Results** list: every render is kept (up to
  eight, the others stored without loss in the scratch folder) to show,
  zoom into and export again; results can be removed. Engine jobs about a
  result take its `id`; new `result.forget` job.
- **Compare**: the result split against, or side by side with, the selected
  source frame (aligned and cropped like the result) or another result, with
  synced zoom and full-resolution detail in both (new `frame.tile` job, which
  aligns only the requested region of a frame).
- **Projects** (`.stackwerk` files): New, Open, Open Recent, Save and Save As
  in the File menu and on the start screen; frame paths relative to the
  project; the window title shows the project and unsaved changes, and
  StackWerk asks before they are lost. A recovery copy of unsaved work is
  offered again after a crash.
- A **command palette** (Ctrl/⌘+K) that finds every command by a few of its
  letters, and keyboard shortcuts for the workspace (render, export, zoom,
  loupe, contributions, clipping, compare, frames and results), changeable
  in **Settings → Keyboard shortcuts**.
- Context menus for frames, the image and results (also from the keyboard:
  the menu key or Shift+F10), tooltips with a short explanation and the
  shortcut, and inline help (**?**) that links to the guide.

### Changed

- A type scale and motion tokens for the whole interface; no animations when
  the system asks for reduced motion.
- Importing reads several frames at the same time (within the memory budget)
  and measures their sharpness.
- **Clear** in the frame list starts a new project and asks first when there
  are unsaved changes.
- Including, leaving out, reordering or adding frames no longer discards the
  shown result, and a cancelled or failed render shows the previous result
  in full again.

## [0.6.0] - 2026-12-13

Faster and leaner stacking with unchanged results: the 60-frame,
33-megapixel reference stack now takes 1.7 to 2.5 minutes instead of 4 to
5.3, within a 4 GB memory budget. After a render, other methods and subjects
are previewed within a second and then rendered in full, reusing the
alignment.

### Changed

- Stacking is much faster and needs less memory. Alignment and fusion now
  run in one streaming pass: every frame is read once (twice for the Depth
  Map method), aligned and fused right away while background threads decode
  the next frames. On the 60-frame, 33-megapixel reference stack the whole
  pipeline including the 16-bit TIFF export takes 105 s (Weighted), 144 s
  (Pyramid) and 149 s (Depth Map) instead of 242 s, 293 s and 319 s, with a
  peak of 3.4–4.0 GB instead of 4.2–5.5 GB.
- A memory budget decides how many frames are decoded at the same time:
  `stackwerk stack --memory <GiB>` (default 4 GiB); the desktop app uses a
  quarter of the computer's memory. The result does not depend on it.
- The ordering pass decodes several frames at the same time.
- Faster filters, focus measures, fusion methods, resampling and Depth Map
  planning (parallel and without whole-image copies), with unchanged results.
- Color conversion and TIFF compression run in parallel; TIFF files are
  written in compressed strips straight from the image.
- On macOS, freed memory goes back to the system right away (the system's
  cache of large blocks had held up to 2 GB).
- The progress of stacking now reads "Aligning and fusing".

### Added

- Previews of another method or subject within a second: after a render, the
  engine keeps small copies of the aligned frames (about 50 megapixels in
  all) and fuses them with the new setting (0.5–0.9 s on the 60-frame
  reference stack), then renders the setting at full resolution. A new
  render of the same frames reuses their alignment.

  ![A preview of another method while the full resolution renders](docs/public/screenshots/workspace-preview.png)

- A disk cache of decoded frames in the desktop app: a new render of another
  setting reads the frames from it instead of decoding them again (83 s
  instead of 106 s for the reference stack with the Pyramid method). It is
  lossless, holds at most twice the size of the input files and is removed
  automatically.
- Developer guide on profiling and performance; fusion benchmarks in the
  performance gate.

## [0.5.0] - 2026-12-13

The first usable app: open your frames (or drop them on the window), check
them in the filmstrip, render with a preset or method, look at the result at
full resolution and export it — all in StackWerk itself, with live progress
and cancellation. The command-line tool gains `stackwerk demo` for the
synthetic demo stack.

### Added

- **Stacking in the app.** Open image files or a folder (or drop them on the
  window), check the frames in the filmstrip (thumbnails, include or leave
  out, reorder), choose a preset or method, render with live progress and
  cancel at any time, inspect the result in the viewer (fit, 100 %, zoom with
  the mouse wheel, pan; full-resolution detail of the visible area) and export
  it as TIFF, PNG, JPEG or DNG with bit depth, color space, optional removal
  of personal metadata and the depth map.
- Frames worth a second look (bumped camera, moving subject, imprecise
  alignment) are listed after rendering.
- Clear messages in English and German when something goes wrong; problems
  are written to a log file in the system's log folder.
- The image engine runs long jobs (import, render, export) on worker threads
  with progress reports and cancellation.
- `stackwerk demo` writes the synthetic demo stack (no photographs) to try
  StackWerk; the documentation's screenshots and the end-to-end tests use it.
- New guide page "Stacking a focus stack" with screenshots.

- Processing pipeline (`stackwerk-pipeline`) shared by the app and the
  command-line tool: import with thumbnails (folders expand to their image
  files), alignment, fusion, previews and export, with progress reports and
  cancellation in every step.

## [0.4.0] - 2026-12-13

Fusion: StackWerk's engine now merges an aligned stack into one image that is
sharp everywhere, with three methods (Pyramid, Depth Map, Weighted), presets
for common subjects and a depth map as a by-product. The command-line tool
gains `stackwerk stack`. The desktop app gets its stacking workflow in 0.5.

### Added

- Fusion engine (`stackwerk-fuse`) with three methods: **Pyramid** (Laplacian
  pyramid; fine overlapping detail such as hairs), **Depth Map** (per-pixel
  depth with sub-frame precision, edge-aware regularization and interpolation
  between neighboring frames; continuous surfaces) and **Weighted** (smooth
  sharpness weights; soft subjects).
- Focus-measure library (modified and sum-modified Laplacian, Tenengrad,
  local variance, Laplacian-of-Gaussian energy) with a noise-aware variant;
  the default was chosen by benchmark on the synthetic suite.
- Protection against noise from blurred frames and against clipped
  highlights; the Pyramid method keeps the luminance within the range of the
  frames, which prevents halos, and takes color from weighted color ratios.
- Depth map as a 16-bit by-product.
- Presets: insects, minerals, flowers, product.
- `stackwerk stack`: aligns and fuses a stack from the command line and writes
  TIFF, PNG, JPEG or DNG, optionally with the depth map.

### Quality

- Fusion baselines per scene, noise and method (SSIM, ΔE2000, halo ratio),
  which may only become stricter; texture scenes meet ROADMAP §6.3.

## [0.3.0] - 2026-12-13

Alignment: StackWerk's engine now lines up the frames of a focus stack to a
fraction of a pixel — frame order, shift, rotation, focus breathing,
brightness differences and lateral chromatic aberration — and reports frames
that look bumped or moved. The command-line tool gains `stackwerk align`. The
desktop app cannot stack images yet; fusion arrives in 0.4.

### Added

- Frame alignment engine (`stackwerk-align`): frame order by recorded focus
  distance or by the progression of sharpness (with a check that keeps a
  consistent given order), reference frame (middle, sharpest, first, last),
  coarse estimate by phase correlation with sub-pixel peaks and rotation and
  scale from the Fourier–Mellin transform, and sub-pixel refinement by
  enhanced-correlation-coefficient maximization with translation, similarity
  (default, covers focus breathing), affine and homography models.
- Long stacks: every frame is chained to its neighbor and aligned straight to
  the reference whenever that is reliable, which stops drift; several
  starting points protect against a misleading coarse estimate.
- Exposure normalization (flicker): a robust gain per channel, plus an
  offset only where the data clearly show one.
- Lateral chromatic aberration: red and blue are fitted to green with a
  radial model, one robust estimate per stack.
- Borders: the largest area all frames cover, a coverage mask, and filling
  of missing borders from the neighboring frame.
- Per-frame report (method, correlation, residual, shift, rotation, scale,
  exposure, chromatic aberration) with flags for failed or low-confidence
  frames, sudden jumps (bumped camera) and local motion (moving subject).
- Resampling with Catmull–Rom bicubic (default), Lanczos-3 or bilinear
  kernels.
- `stackwerk align`: aligns a stack from the command line and writes aligned
  16-bit or float TIFF files, a JSON report and a coverage mask, with three
  sequential passes so memory stays at a few frames.
- The focus distance recorded in EXIF (`SubjectDistance`) is read for the
  frame order.

### Changed

- Quality lab: defocus now treats every object of a scene as one surface whose
  depth layers add up with linear weights, and only separate objects occlude
  each other. Slanted surfaces keep their geometry when blurred; before, the
  layering shifted them by up to 0.4 px, which no alignment could match.

### Quality

- Alignment accuracy gates (ROADMAP §6.3) on realistic synthetic stacks: at
  most 0.05 px translation, 0.01° rotation and 0.05 % scale for every frame,
  also for chained and direct alignment and under strong noise and flicker;
  property tests on random transforms.

## [0.2.1] - 2026-12-13

The image core: StackWerk's engine now reads, color-manages and writes every
supported format. This is the first published release of the 0.2 series and
contains everything below.

### Fixed

- The engine builds on systems where C characters are unsigned (Linux on
  arm64); this stopped the publication of 0.2.0.

### Added

- Engine image core: planar 32-bit float images, tiled processing with an
  apron (tile-by-tile results equal whole-image results), a shared memory
  budget and memory-mapped scratch files for large stacks.
- Image decoders for TIFF (8/16/32-bit integer, 16/32/64-bit float; none,
  LZW, Deflate and PackBits compression; strips and tiles; BigTIFF), JPEG,
  PNG (8/16-bit, palette) and WebP (lossy and lossless). Pictures are turned
  upright according to their EXIF orientation; embedded ICC profiles and EXIF
  data are kept. Damaged or hostile files produce an error, never a crash.
- RAW and DNG decoding with LibRaw (bundled, used under CDDL-1.0): neutral
  settings (camera white balance and color matrix, no automatic brightness, no
  tone curve), linear 16-bit output in Rec. 2020, a choice of demosaicing
  methods and a fast half-size mode for previews. Camera, lens and exposure
  data are read with the image.
- Image encoders: TIFF (8/16-bit integer and 32-bit float; no compression,
  LZW or Deflate), PNG (8/16-bit), JPEG (quality 1–100 and chroma subsampling
  4:4:4, 4:2:2 or 4:2:0, StackWerk's own encoder) and linear DNG (16-bit or
  32-bit float, linear Rec. 2020) for RAW-based stacks. ICC profiles, EXIF and
  XMP are embedded where the format allows. Files are written atomically, so
  an interrupted export never leaves a broken file.
- Result metadata: descriptive EXIF fields (camera, lens, exposure, date) are
  copied from a reference frame with the orientation reset to upright;
  thumbnails and maker notes are dropped. An XMP packet records StackWerk's
  version, the fusion method, its parameters and the number of frames. GPS
  positions, serial numbers and owner or artist names can be stripped.
- Color management with Little CMS: every frame is converted into a linear
  Rec. 2020 working space (from its embedded ICC profile, from sRGB if there
  is none, or directly for RAW files). Results can be written in sRGB,
  Display P3, an Adobe RGB (1998) compatible space, ProPhoto RGB, linear
  Rec. 2020 or the source profile, with the matching ICC profile embedded.
- CIEDE2000 color difference for the quality measurements, verified against
  the published reference data.
- Quality lab: five synthetic scenes with known all-in-focus image and depth
  map (fine texture, crossing hairs, specular highlights, smooth gradients,
  high-contrast edges) and a stack generator with occlusion-aware defocus,
  focus breathing, sub-pixel motion, flicker, chromatic aberration and sensor
  noise. Metrics: PSNR, SSIM, MS-SSIM, mean ΔE2000, a halo metric, acutance
  and registration error.
- Command-line tool: `stackwerk info <files>` describes images (format, size,
  color, camera and exposure); `stackwerk convert` converts between TIFF,
  PNG, JPEG and DNG with color-space, bit-depth, compression, JPEG quality and
  subsampling, metadata and RAW options; `stackwerk benchmark decode` reports
  decode time and peak memory per file.

### Quality

- Fuzzing of every decoder, LibRaw and the EXIF handling with cargo-fuzz,
  run for ten minutes per target every week. It already found a TIFF file
  that made the decoder try to allocate 118 GB: every decoder now enforces
  fixed memory limits (4 GiB of image data, 16 MiB per metadata value), and
  panics inside third-party JPEG code are turned into errors. All findings
  are regression tests.
- Engine benchmarks (decode, encode, color, generator, SSIM) normalized by a
  calibration workload; CI fails when one becomes more than 10 % slower than
  the committed baseline.

## [0.2.0] - 2026-12-12 [YANKED]

Not published: the Linux arm64 packages failed to build. All of its changes
are part of 0.2.1 (listed above).

## [0.1.0] - 2026-12-12

The foundation release: an empty but real app that is built, tested and
released for Windows, macOS and Linux on x64 and arm64.

![The StackWerk main window](docs/public/screenshots/main-window-light.png)

### Added

- **Desktop app** for Windows, macOS and Linux (x64 and arm64), built with
  Electron. One window, one instance: starting StackWerk again brings the
  existing window to the front, and closing the window quits the app on every
  operating system, macOS included.
- **Welcome screen** with the five steps StackWerk will cover (import, align,
  fuse, retouch, export), a note about the early preview and a link to the
  roadmap. The interface follows the system's light or dark appearance.
- **Image engine in Rust**, running in its own crash-isolated process. The
  _Image engine_ card shows its version, platform, CPU threads and build, and
  measures the round trip from the window to the engine and back
  (_Test connection_). If the engine crashes, it restarts by itself and the
  window reconnects.
- **Pre-release notice** on first start (it must be acknowledged once), in the
  About dialog and under _Help → Pre-release Notice_.
  ![The pre-release notice](docs/public/screenshots/first-start-notice.png)
- **About dialog** with the app, engine, Electron, Chromium and Node.js
  versions and the operating system.
  ![The About dialog](docs/public/screenshots/about-dialog.png)
- **English and German** interface, including the native menu. The default
  follows the system language; _Settings → Language_ and _View → Language_
  switch immediately without a restart.
  ![The settings in German](docs/public/screenshots/settings-language-de.png)
- **Native menu** with translated File, Edit, View, Window and Help menus and
  links to the documentation, release notes and issue tracker.
- **Command-line tool** `stackwerk` with `--version` and `info` (text or
  `--json`).
- **Project icon**: thin focus planes merging into one sharp layer, used for
  the app, window, dock and taskbar, installers, Linux packages, the
  documentation and the README.
- **Security**: sandboxed renderer with context isolation and without Node.js
  integration, a strict Content Security Policy, a private `app://` scheme,
  blocked navigation, new windows and permissions, typed IPC that only answers
  the app's own page, and hardened Electron fuses in packaged builds.
- **Packages**: Windows installer and portable app (x64, arm64); macOS disk
  image and zip (universal, Apple Silicon, Intel); Linux AppImage, deb, rpm,
  pacman, snap, flatpak and tar.gz (x64, arm64); command-line archives for all
  six platforms; `SHA256SUMS.txt`. A release must contain exactly these 31
  files.
- **Documentation**: user guide (installation, getting started, settings),
  reference (command-line tool, menus) and developer guide (setup,
  architecture, testing, releasing), with screenshots generated from the app.
- Repository basics: MIT license, contributing guide, code of conduct,
  security policy, provenance register and generated third-party notices.

### Quality

- 100 % line and branch coverage for Rust, TypeScript and the build scripts,
  merged across Windows, macOS and Linux in CI.
- End-to-end tests of the real app on all three systems: first start,
  engine round trip, language switching, About, quitting, single instance,
  sandbox and Content Security Policy, and engine crash recovery.
- License policy (`cargo deny`, npm license check), personal-data scan on
  every commit and in CI, strict linting (ESLint, Clippy pedantic, Stylelint,
  markdownlint, Prettier, rustfmt, actionlint).

[Unreleased]: https://github.com/Ujap1994/StackWerk/compare/v0.6.0...HEAD
[0.6.0]: https://github.com/Ujap1994/StackWerk/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/Ujap1994/StackWerk/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/Ujap1994/StackWerk/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/Ujap1994/StackWerk/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/Ujap1994/StackWerk/compare/v0.1.0...v0.2.1
[0.2.0]: https://github.com/Ujap1994/StackWerk/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Ujap1994/StackWerk/releases/tag/v0.1.0
