# StackWerk Roadmap

**Status:** M5 done, v0.6.0 released (2026-12-13); the maintainer's judgments
(M3 results, M4 reference stack in the app) are still open. Next: **M6 – Pro
UI/UX** (target release v0.7.0).

This roadmap is a living document. It is updated with every feature, and every
change is recorded in the [roadmap changelog](#13-roadmap-changelog).

> **Pre-release software.** StackWerk is under active development and has not
> reached version 1.0.0. Features may change, and results and project files may
> not be compatible between versions. Keep your original images and do not rely
> on StackWerk as your only tool for important work. Provided "as is", without
> warranty of any kind.

---

## Table of contents

1. [Vision](#1-vision)
2. [Guiding principles](#2-guiding-principles)
3. [Technology decision](#3-technology-decision)
4. [Architecture](#4-architecture)
5. [Quality gates and Definition of Done](#5-quality-gates-and-definition-of-done)
6. [Performance budgets](#6-performance-budgets)
7. [Releases and packaging (31 assets)](#7-releases-and-packaging-31-assets)
8. [Milestone overview](#8-milestone-overview)
9. [Milestone details](#9-milestone-details)
10. [File format matrix](#10-file-format-matrix)
11. [Requirements traceability](#11-requirements-traceability)
12. [Risks and open decisions](#12-risks-and-open-decisions)
13. [Roadmap changelog](#13-roadmap-changelog)

---

## 1. Vision

StackWerk is a free, open-source focus-stacking application for macro
photographers, written from scratch. Drop a folder of focus-bracketed shots on
the window and get a sharp, clean, natural-looking image back, fast, on any
desktop operating system.

StackWerk does **one thing**: focus stacking.

- **Import** RAW, TIFF, JPEG, PNG and WebP stacks. RAW is decoded neutrally;
  there is no RAW editing.
- **Align** frames automatically: shift, rotation, scale (focus breathing),
  brightness flicker and lateral chromatic aberration.
- **Fuse** with several complementary methods: Depth Map, Pyramid and Weighted
  (plus an experimental Wavelet method).
- **Retouch** the result by painting details back in from any source frame.
- **Export** 16-bit TIFF, DNG, JPEG or PNG with metadata and color profile, and
  hand the result back to the user's own photo editor.
- **Automate** with batch processing, automatic stack detection, sub-stacks,
  a watch folder and a full command-line interface.

## 2. Guiding principles

| #   | Principle                    | What it means in practice                                                                                                                                                              |
| --- | ---------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | **Image quality first**      | Every method is measured against synthetic ground truth (PSNR, SSIM, ΔE2000, halo metric). Thresholds only get stricter. Processing runs in 32-bit float, linear light, color-managed. |
| 2   | **Performance is a feature** | Streaming tile pipeline with bounded memory, GPU compute with CPU fallback, measurable budgets (§6) checked in CI.                                                                     |
| 3   | **Usability is mandatory**   | Good defaults that work without touching a slider, drag-and-drop everywhere, live preview, undo for everything, explanations in the UI.                                                |
| 4   | **Stacking only**            | No RAW editor, no generic photo editor. The result goes back to the user's editor.                                                                                                     |
| 5   | **Original work**            | Written from scratch from published literature and own design; sources in `docs/PROVENANCE.md`; dependencies with compatible licenses only.                                            |
| 6   | **Tested to 100 %**          | 100 % line and branch coverage, E2E on three operating systems, image-quality and performance gates, fuzzing, mutation testing.                                                        |
| 7   | **Never lose work**          | Crash-isolated engine, autosave, crash recovery, atomic writes, originals are never modified.                                                                                          |
| 8   | **Private by default**       | No telemetry, no account, works fully offline. The only network call is an optional update check.                                                                                      |
| 9   | **Runs everywhere**          | Windows, macOS and Linux, x64 and arm64, from one code base.                                                                                                                           |

## 3. Technology decision

**Recommendation: Electron + TypeScript for the app, Rust for the image engine.**

| Layer            | Choice                                                                                                            | Why                                                                                                                                             |
| ---------------- | ----------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| Desktop shell    | **Electron** (latest stable)                                                                                      | One UI code base for Windows, macOS and Linux on x64 and arm64; mature packaging for every format in §7; Playwright can drive it for E2E tests. |
| UI               | **TypeScript (strict) + React + Vite**                                                                            | Largest ecosystem, excellent testing story (Vitest, Testing Library, Playwright), easy to build a modern, fluid UI.                             |
| UI components    | Own design system on CSS variables, accessible primitives (Radix UI, MIT), icons from an MIT icon set or own SVGs | Modern look, dark and light themes, keyboard and screen-reader accessible.                                                                      |
| Image viewer     | **WebGL2** tiled renderer (WebGPU when stable in Electron on all targets)                                         | Smooth 60 fps zoom and pan on 30–100 MP images, 16-bit float textures.                                                                          |
| Image engine     | **Rust** (stable)                                                                                                 | C/C++ speed with SIMD, safe parallelism (rayon), memory safety (corrupt files cannot crash the app), cross-compiles to all six targets.         |
| GPU compute      | **wgpu** (WGSL shaders)                                                                                           | One code path for Metal (macOS), DirectX 12 (Windows) and Vulkan (Linux); CPU fallback for everything.                                          |
| Engine ↔ app     | **napi-rs** native addon, running in an Electron utility process                                                  | Native speed, prebuilt per platform, a crash in the engine never takes down the UI.                                                             |
| RAW decoding     | **LibRaw** (used under its CDDL-1.0 option) behind a thin own Rust FFI wrapper                                    | The proven open decoder for hundreds of cameras; neutral settings only.                                                                         |
| Color management | **lcms2** (MIT)                                                                                                   | ICC profiles in and out, accurate conversions.                                                                                                  |
| Docs and website | **VitePress** on GitHub Pages                                                                                     | Markdown docs and landing page in one site, built in CI.                                                                                        |

Rejected alternatives, in short: pure JavaScript/WebAssembly is several times
slower and memory-limited for 100-frame stacks of 30+ MP; C++ with a large
vision library makes cross-platform builds and memory safety harder and adds
little because the algorithms are our own; Python-based desktop apps are hard
to package for 24 formats and slow to start.

## 4. Architecture

```text
┌──────────────────────────── Electron app ─────────────────────────────┐
│ Renderer (sandboxed, React)        Main process                       │
│  - Filmstrip, viewer, inspector    - Single-instance lock, windows    │
│  - Retouch, queue, settings        - Menus, dialogs, file access      │
│  - i18n DE/EN, themes              - Settings, recent projects        │
│        ▲  typed IPC (preload)         ▲                               │
│        │  preview tiles via MessagePort (transferable buffers)        │
│        ▼                              ▼                               │
│ Utility process "engine host" (crash-isolated)                        │
│  - Job queue, progress, cancel      loads stackwerk-node (napi-rs)    │
└───────────────────────────────────────┬───────────────────────────────┘
                                        │
┌──────────────────────────── Rust workspace ───────────────────────────┐
│ stackwerk-core   image buffers (f32, planar), tiles, memory budget,   │
│                  scratch spill (mmap), pipeline graph, cancellation   │
│ stackwerk-io     decoders/encoders, LibRaw FFI, EXIF/XMP, ICC, DNG    │
│ stackwerk-align  ordering, phase correlation, ECC, CA, flicker        │
│ stackwerk-fuse   focus measures, Depth Map, Pyramid, Weighted, Wavelet│
│ stackwerk-retouch brush engine, retouch layers                        │
│ stackwerk-gpu    wgpu device, WGSL kernels, CPU/GPU parity            │
│ stackwerk-lab    synthetic stack generator, quality metrics, benches  │
│ stackwerk-node   napi-rs bindings for the app                         │
│ stackwerk-cli    `stackwerk` command-line tool (headless, batch)      │
└───────────────────────────────────────────────────────────────────────┘
```

Key design points:

- **Streaming tiles.** Frames are processed in tiles (for example 512 × 512
  with an apron for filters and pyramids). Peak memory depends on the tile size
  and the memory budget, not on the number of frames.
- **Linear float pipeline.** Decode → linear working space (32-bit float) →
  align → fuse → retouch → convert to the output profile → encode.
- **Proxy preview.** Every parameter change first renders a downscaled proxy
  (target below one second), then refines to full resolution.
- **Determinism.** The same input and settings produce the same output on the
  same backend; CPU and GPU results agree within a documented tolerance.
- **Originals are read-only.** All intermediate data lives in a scratch folder
  with a size limit and automatic cleanup.

Repository layout (target):

```text
apps/desktop/          Electron app (main, preload, renderer)
crates/                Rust workspace (see above)
assets/icon/           stackwerk.svg and generated icon sets
docs/                  VitePress site: guide, reference, PROVENANCE.md, ADRs
scripts/               build, icon, version, release-notes, install scripts
tests/e2e/             Playwright tests (also produce docs screenshots/videos)
.github/workflows/     ci, release, release-snap, pages, weekly (mutation, fuzz)
```

## 5. Quality gates and Definition of Done

### 5.1 CI gates (every push)

| Gate                     | Tool                                              | Threshold                                              |
| ------------------------ | ------------------------------------------------- | ------------------------------------------------------ |
| Formatting               | Prettier, rustfmt                                 | no diff                                                |
| Lint                     | ESLint (strict), Clippy (`-D warnings`, pedantic) | 0 findings                                             |
| Types                    | `tsc --noEmit` strict                             | 0 errors                                               |
| Unit + integration tests | Vitest, `cargo test`                              | all pass                                               |
| Coverage                 | Vitest, `cargo llvm-cov`                          | **100 % lines and branches**                           |
| E2E                      | Playwright for Electron on Windows, macOS, Linux  | all pass                                               |
| Image quality            | stackwerk-lab suite                               | per-method thresholds (§6.3)                           |
| Performance              | criterion + end-to-end timings                    | ≤ 10 % regression                                      |
| i18n                     | key-set comparison DE ↔ EN                        | identical                                              |
| Licenses and advisories  | `cargo deny`, JS license check, `npm audit`       | allowed licenses only, no known high/critical advisory |
| Anonymity                | secret and personal-data scan of the diff         | 0 findings                                             |

Weekly: mutation testing (`cargo mutants`, Stryker), fuzzing of all decoders,
large-stack soak test.

### 5.2 Definition of Done (every task)

- [ ] Implemented, with tests; coverage stays at 100 %.
- [ ] All CI gates green on all three operating systems.
- [ ] Every UI string exists in German and English.
- [ ] User guide page updated; screenshots regenerated by Playwright.
- [ ] CHANGELOG entry; ROADMAP checkbox ticked.
- [ ] Algorithms cited in `docs/PROVENANCE.md`.
- [ ] No personal data in the diff.

## 6. Performance budgets

The budgets are **measured, not assumed**. M5 recorded real numbers on the
reference machine and the CI runners and fixed the budgets below. The
maintainer puts result quality first: up to 4–5 minutes and 5–6 GB for 60
frames are acceptable when quality needs them, so no budget may be met by
lowering quality.

**Reference machine:** Apple M3 (8 CPU / 10 GPU cores), 16 GB RAM.
**Reference stack:** 60 RAW frames, 33 MP (7008 × 4672), full-frame, 105 mm
macro at f/8, about 3.8 GB.

### 6.1 Processing

Measured in M1 on the reference machine (release build, one frame after the
other, no parallel decoding yet): decoding the 60 RAW frames of the reference
stack takes **54.8 s** with AHD demosaicing (0.91 s per frame, peak 765 MB)
and **8.0 s** in half-size mode (0.13 s per frame, peak 341 MB).
Measured in M2: aligning the reference stack with `stackwerk align` (report
only, including its two decoding passes) takes **106 s** with a peak of
2.4 GB; the alignment itself takes about 0.7 s per frame, and all 60 frames
align directly to the reference without flags.
Measured in M3: aligning and fusing the reference stack with `stackwerk stack`
(CLI, sequential passes, CPU only) takes **242 s / 4.2 GB** (Weighted),
**293 s / 5.5 GB** (Pyramid) and **319 s / 5.0 GB** (Depth Map, which reads
the frames once more). Decoding alone is about half of it; both the time and
the memory budget are M5 work (tiles, parallel decoding, GPU).
Measured in M5 with one streaming pass (frames decoded ahead in the
background, parallel filters, fusion, color conversion and TIFF
compression; CPU only, default memory budget of 4 GiB, including the 16-bit
TIFF export): **105 s / 3.4 GB** (Weighted), **144 s / 4.0 GB** (Pyramid) and
**149 s / 3.8 GB** (Depth Map), peak resident memory. One frame costs about
4.4 CPU seconds; decoding, alignment and resampling are now the larger part.
A preview of another fusion setting from the proxies of the 60 frames
(1004 × 670 pixels each) takes **0.49 s** (Weighted), **0.87 s** (Pyramid) and
**0.56 s** (Depth Map), including the JPEG for the viewer. Rendering another
setting in full again reuses the alignment and the frame cache: **83 s**
(Pyramid) instead of 144 s.

Measured in M5 on the CI runner (ubuntu-latest, 4 vCPU, AMD EPYC 9V74) with
the synthetic demo stack (24 frames, 2400 × 1600, 16-bit TIFF), the
**Performance** job: **36.8 s / 0.61 GB** (Weighted), **37.9 s / 0.84 GB**
(Pyramid) and **44.3 s / 0.66 GB** (Depth Map); on the reference machine the
same stack takes 12.2 s, 12.7 s and 15.6 s with 0.44–0.48 GB.

Final budgets for the reference stack on the reference machine:

| Measure                                                      | Budget                                     | Measured (M5)               |
| ------------------------------------------------------------ | ------------------------------------------ | --------------------------- |
| Full pipeline (decode, align, fuse, 16-bit TIFF export), CPU | ≤ 150 s                                    | 105 s / 144 s / 149 s       |
| Same with the optional GPU backend (M10)                     | ≤ 60 s                                     | —                           |
| Proxy preview after a parameter change                       | ≤ 1 s                                      | 0.49 s / 0.87 s / 0.56 s    |
| New full render of another setting                           | ≤ 120 s                                    | 83 s (Pyramid)              |
| Peak RAM, any number of frames                               | ≤ 4 GB by default (configurable budget)    | 3.4 GB / 4.0 GB / 3.8 GB    |
| Scratch disk use                                             | ≤ 2 × input size, cleaned up automatically | ≤ 2 × input size (app only) |

Times are given for Weighted / Pyramid / Depth Map. The CI performance gate
fails when a benchmark becomes more than 10 % slower than its baseline for
the machine type (`benchmarks/baseline.json`).

### 6.2 User interface

| Measure                         | Target  |
| ------------------------------- | ------- |
| Cold start to usable window     | ≤ 2 s   |
| Pan and zoom in the viewer      | 60 fps  |
| Input latency (clicks, sliders) | ≤ 50 ms |
| Thumbnails for 60 RAW frames    | ≤ 5 s   |

### 6.3 Image quality (synthetic ground truth)

| Measure                                                | Initial target                         |
| ------------------------------------------------------ | -------------------------------------- |
| SSIM of the fused result vs. all-in-focus ground truth | ≥ 0.98 (texture scenes)                |
| Mean color error ΔE2000                                | ≤ 1.0                                  |
| Halo metric at depth discontinuities                   | baseline set in M3, then only stricter |
| Alignment error: translation / rotation / scale¹       | ≤ 0.05 px / ≤ 0.01° / ≤ 0.05 %         |

¹ Measured per frame on 12-frame synthetic stacks of 960 × 720 pixels with
defocus, breathing, flicker, noise and chromatic aberration. The error of
strongly defocused frames is limited by the detail they carry and falls with
the image size (see `docs/development/quality-lab.md`).

## 7. Releases and packaging (31 assets)

Every release publishes exactly these 31 assets on GitHub Releases. The release
workflow builds them on native runners (x64 and arm64 for each OS), checks the
count and fails if one is missing. Versions below 1.0.0 are marked as
pre-releases and carry the disclaimer.

| #     | Platform                | Asset                                                             |
| ----- | ----------------------- | ----------------------------------------------------------------- |
| 1     | Windows x64             | `StackWerk-<v>-win-x64-setup.exe` (installer)                     |
| 2     | Windows x64             | `StackWerk-<v>-win-x64-portable.exe`                              |
| 3     | Windows arm64           | `StackWerk-<v>-win-arm64-setup.exe` (installer)                   |
| 4     | Windows arm64           | `StackWerk-<v>-win-arm64-portable.exe`                            |
| 5     | macOS Universal         | `StackWerk-<v>-mac-universal.dmg`                                 |
| 6     | macOS Universal         | `StackWerk-<v>-mac-universal.zip`                                 |
| 7     | macOS Apple Silicon     | `StackWerk-<v>-mac-arm64.dmg`                                     |
| 8     | macOS Apple Silicon     | `StackWerk-<v>-mac-arm64.zip`                                     |
| 9     | macOS Intel             | `StackWerk-<v>-mac-x64.dmg`                                       |
| 10    | macOS Intel             | `StackWerk-<v>-mac-x64.zip`                                       |
| 11–12 | Linux x64 / arm64       | `StackWerk-<v>-linux-{x64,arm64}.AppImage`                        |
| 13–14 | Linux x64 / arm64       | `StackWerk-<v>-linux-{x64,arm64}.deb` (Debian, Ubuntu, Mint)      |
| 15–16 | Linux x64 / arm64       | `StackWerk-<v>-linux-{x64,arm64}.rpm` (Fedora, openSUSE)          |
| 17–18 | Linux x64 / arm64       | `StackWerk-<v>-linux-{x64,arm64}.pacman` (Arch, CachyOS, Manjaro) |
| 19–20 | Linux x64 / arm64       | `StackWerk-<v>-linux-{x64,arm64}.snap`                            |
| 21–22 | Linux x64 / arm64       | `StackWerk-<v>-linux-{x64,arm64}.flatpak`                         |
| 23–24 | Linux x64 / arm64       | `StackWerk-<v>-linux-{x64,arm64}.tar.gz`                          |
| 25–26 | CLI Linux x64 / arm64   | `stackwerk-cli-<v>-linux-{x64,arm64}.tar.gz`                      |
| 27–28 | CLI macOS arm64 / x64   | `stackwerk-cli-<v>-mac-{arm64,x64}.tar.gz`                        |
| 29–30 | CLI Windows x64 / arm64 | `stackwerk-cli-<v>-win-{x64,arm64}.zip`                           |
| 31    | All                     | `SHA256SUMS.txt`                                                  |

Release flow: Conventional Commits → `scripts/version.mjs` bumps all
`package.json` and `Cargo.toml` files and the CHANGELOG → tag `vX.Y.Z` →
`release.yml` builds, tests and publishes → release notes generated from the
CHANGELOG (English, detailed, with screenshots, disclaimer below 1.0.0) →
assets verified → newest build installed on the maintainer's machine.

Code signing: none by default (macOS builds are ad-hoc signed). See open
decision D2.

## 8. Milestone overview

| Milestone | Content                                 | Release               | Status      |
| --------- | --------------------------------------- | --------------------- | ----------- |
| **M0**    | Foundation and delivery pipeline        | v0.1.0                | ✅ released |
| **M1**    | Image core, I/O, color and quality lab  | v0.2.1                | ✅ released |
| **M2**    | Alignment                               | v0.3.0                | ✅ released |
| **M3**    | Fusion engines                          | v0.4.0                | ✅ released |
| **M4**    | First usable app (MVP UI)               | v0.5.0                | ✅ released |
| **M5**    | Performance engine (streaming, preview) | v0.6.0                | ⬜ next     |
| **M6**    | Pro UI/UX                               | v0.7.0                | ⬜          |
| **M7**    | Retouching                              | v0.8.0                | ⬜          |
| **M8**    | Workflow and automation                 | v0.9.0                | ⬜          |
| **M9**    | Extras                                  | v0.10.0               | ⬜          |
| **M10**   | Documentation, website and hardening    | v0.11.0 → v1.0.0-rc.1 | ⬜          |
| **M11**   | Version 1.0.0                           | v1.0.0                | ⬜          |

Patch releases (v0.x.y) ship fixes between milestones. ✋ marks a checkpoint
where the maintainer tests and accepts before the milestone is closed.

## 9. Milestone details

### M0 – Foundation and delivery pipeline → v0.1.0

Goal: an empty but real app that is built, tested, released in all 31 formats
and installed automatically, so every later feature ships without friction.

- [x] Repository basics: `LICENSE` (D1), `README.md` with icon and disclaimer,
      `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `CHANGELOG.md`,
      `.editorconfig`, `docs/PROVENANCE.md`, generated `THIRD_PARTY_NOTICES.md`.
- [x] Monorepo: npm workspaces (`apps/desktop`) and a Cargo workspace
      (`crates/*`); pinned toolchains (`rust-toolchain.toml`, `engines`).
- [x] **Icon:** design `assets/icon/stackwerk.svg` (own motif: thin focus planes
      merging into one sharp layer), generate `.icns`, `.ico`, PNG sets,
      favicon, Linux and Flatpak icons with `scripts/generate-icons.mjs`
      (`.icns` and `.ico` are derived by electron-builder); use it in app,
      window, dock/taskbar, installers, README, docs, website.
- [x] Electron shell: single-instance lock; closing the window quits the app on
      every OS; `contextIsolation`, `sandbox`, no `nodeIntegration`, strict CSP;
      typed preload IPC; utility-process engine host; native menu.
- [x] Disclaimer: About dialog and one-time first-start notice.
- [x] i18n with i18next: German and English, system language by default,
      switch in settings without restart, key-set test.
- [x] Rust skeleton: `stackwerk-core`, `stackwerk-node` (napi-rs),
      `stackwerk-cli` (`stackwerk --version`, `stackwerk info`); one real round
      trip UI → engine → Rust → UI visible in the app.
- [x] Tooling: ESLint, Prettier, strict `tsc`, Clippy, rustfmt, commitlint,
      lefthook pre-commit hooks, `cargo deny`, JS license check, personal-data
      scan.
- [x] Tests: Vitest with 100 % thresholds, `cargo llvm-cov` with a 100 % gate,
      Playwright E2E smoke test (start, switch language, About, quit).
- [x] `ci.yml`: lint, types, unit tests, coverage, E2E on Windows, macOS and
      Linux, build check, caching.
- [x] `release.yml` (+ `release-snap.yml`): native runners, 24 desktop
      packages, 6 CLI archives, `SHA256SUMS.txt`, asset-count check, pre-release
      flag and disclaimer below 1.0.0.
- [x] `scripts/version.mjs`, `scripts/release-notes.mjs`.
- [x] `scripts/install-latest-macos.sh`: download, verify checksum, replace the
      installed app, clean up older copies.
- [x] Docs skeleton (VitePress) building in CI (published in M10).
- [x] Release **v0.1.0** with all 31 assets; installed locally and started.

Exit criteria: CI green on three OS; release with 31 assets; the installed app
starts, shows the disclaimer, switches between German and English and quits
cleanly.

### M1 – Image core, I/O, color and quality lab → v0.2.0

Goal: read and write every supported format losslessly, process in a correct
color pipeline, and have the measuring tools that every later quality gate
depends on.

- [x] Image model: planar `f32` buffers, tiles with apron, memory-budget
      manager, memory-mapped scratch spill for large stacks.
- [x] Decoders: TIFF (8/16/32-bit float; none, LZW, Deflate, PackBits; strips
      and tiles; BigTIFF), JPEG (with EXIF orientation), PNG (8/16-bit), WebP.
- [x] RAW via LibRaw behind an own FFI wrapper: neutral settings (camera white
      balance, no auto brightness, linear 16-bit), selectable demosaic quality;
      DNG input.
- [x] Encoders: TIFF 16-bit and 32-bit float (Deflate, LZW, none), JPEG
      (quality, subsampling), PNG 16-bit, **linear DNG** for RAW-based stacks.
- [x] Metadata: copy EXIF/XMP from a reference frame, embed ICC, add
      StackWerk processing info to XMP (method, parameters, frame count);
      option to strip personal fields (GPS, serial numbers, owner).
- [x] Color: lcms2; source profile → linear working space → output profile
      (sRGB, Display P3, Adobe RGB, ProPhoto, or source); RAW via camera
      matrix; tests with known color patches (ΔE2000).
- [x] **Synthetic stack generator** (`stackwerk-lab`): ground-truth sharp image
      and depth map → thin-lens defocus per frame, focus breathing, sub-pixel
      shift and rotation, exposure flicker, Poisson-Gaussian noise, lateral
      chromatic aberration. Scenes: fine textures, crossing hairs and bristles
      at different depths, specular highlights, smooth gradients, high-contrast
      edges (halo test).
- [x] Metrics: PSNR, SSIM, MS-SSIM, ΔE2000, halo metric, acutance,
      registration error.
- [x] Benchmark harness (criterion + end-to-end timings as JSON) and a CI
      performance job.
- [x] Local reference-stack runner: decodes the maintainer's private stack and
      reports time and memory (never committed).
- [x] Fuzzing of all decoders (`cargo fuzz`).
- [x] CLI: `stackwerk info`, `stackwerk convert`.

Exit criteria: round-trip tests for every format; generator and metrics in CI;
decode time of the reference stack measured.

### M2 – Alignment → v0.3.0

Goal: frames line up to a fraction of a pixel, including focus breathing,
without drift over long stacks.

- [x] Frame order: by EXIF focus distance when present, else by the
      progression of sharpness; detect reversed stacks; manual override.
- [x] Reference frame: middle (default), sharpest, first or last.
- [x] Coarse estimate: phase correlation, log-polar transform for rotation and
      scale.
- [x] Refinement: coarse-to-fine ECC maximization with motion models
      translation, similarity (default; covers focus breathing), affine and
      homography; robust to brightness differences.
- [x] Long stacks: neighbor-to-neighbor chaining vs. direct-to-reference with
      drift control, chosen automatically.
- [x] Exposure normalization (flicker): robust gain and offset per channel.
- [x] Lateral chromatic aberration: align red and blue to green with a radial
      model.
- [x] Borders: auto-crop to the common area or fill from the nearest valid
      frame; visible mask of invalid areas.
- [x] Per-frame report (residual, confidence) and outlier detection (moved
      subject, bumped camera).
- [x] Tests: accuracy gates from §6.3; noise and flicker robustness; property
      tests.
- [x] CLI: `stackwerk align`.

Exit criteria: accuracy gates green; the reference stack aligns without visible
drift.

### M3 – Fusion engines → v0.4.0

Goal: three complementary, high-quality methods with defaults that work.

- [x] Focus-measure library (modified Laplacian / sum-modified Laplacian,
      Tenengrad, local variance, LoG energy, noise-aware variants), selected by
      benchmark on the synthetic suite.
- [x] **Depth Map** method: per-pixel focus index → depth map → edge-aware
      regularization (guided filter, weighted median) → interpolation between
      neighboring frames → soft transitions. Best for continuous surfaces;
      keeps colors and contrast faithful.
- [x] **Pyramid** method: Laplacian pyramid fusion with salience selection and
      consistency verification, halo and contrast control, fusion on luminance
      with chroma from weights to avoid color shifts. Best for overlapping fine
      structures (hairs, antennae, bristles).
- [x] **Weighted** method: smooth per-pixel weights from the focus measure with
      radius and smoothing. Most natural look on soft subjects.
- [ ] **Wavelet** method (experimental flag): complex-wavelet fusion; shipped
      only if it wins at least one scene class in the quality suite. Not part
      of v0.4.0: the three methods already cover every scene class; revisit
      when a scene class lacks a winner.
- [x] Parameters with good defaults (radius, smoothing) and presets: Insects /
      hairy subjects, Minerals / textures, Flowers / soft, Product / studio.
- [x] Noise and highlight handling: no noise pickup from blurred frames,
      protection of specular highlights.
- [x] Depth map as a by-product (16-bit).
- [x] Quality gates per method (§6.3); baselines recorded, then only stricter.
- [x] CLI: `stackwerk stack --method depthmap|pyramid|weighted …`.
- [ ] ✋ Maintainer judges the three results of the reference stack (results
      ready; the maintainer chose to judge them later and continue).

### M4 – First usable app (MVP UI) → v0.5.0

Goal: the maintainer stacks real photos in the installed app.

- [x] Open by dialog or drag and drop (files or a folder), import progress,
      thumbnails.
- [x] Filmstrip with order and include/exclude per frame.
- [x] Viewer: fit, 100 %, zoom, pan, full-resolution tiles of the visible area
      (rendered as images; a WebGL2 tile renderer follows with M5/M6).
- [x] Inspector: method, parameters, presets; Render with progress and Cancel.
- [x] Export dialog: format, bit depth, color profile, file name, location
      (default: next to the source files).
- [x] Engine host: job queue, cancellation, crash isolation with a friendly
      message.
- [x] Clear error messages in German and English; log file.
- [x] E2E: complete flow with the synthetic demo stack on three OS; screenshot
      tests.
- [x] Docs: "Getting started" with generated screenshots; first screenshots in
      the README.
- [ ] ✋ Maintainer stacks the reference stack in the app (v0.5.0 is ready for
      it).

### M5 – Performance engine → v0.6.0

Goal: meet the budgets in §6 with bounded memory on any stack size.

- [x] End-to-end streaming tile pipeline with a memory budget (default
      configurable, for example 25 % of RAM); prefetch and parallel decode.
- [x] CPU path: rayon, SIMD, cache-friendly tiling.
- [x] Proxy preview ≤ 1 s with progressive refinement to full resolution.
- [x] Disk cache for decoded and aligned frames (size limit, auto cleanup).
- [x] Measure on the reference machine and the CI runners; write the final
      budgets into §6.
- [x] Profiling guide in the developer docs; performance gate in CI.

### M6 – Pro UI/UX → v0.7.0

Goal: a modern, fluid, self-explanatory interface.

- [x] Design system: tokens, dark (default) and light theme, accent color,
      typography, motion; consistent icons.
- [x] Layout: resizable panels; filmstrip with a per-frame sharpness curve;
      contribution overlay that shows which frame is used where.
- [x] Viewer: pixel-accurate 1:1 up to 1600 %, loupe, split and side-by-side
      compare (result vs. source frame vs. another method) with synced zoom,
      histogram, clipping warning, depth-map overlay.
- [x] Render several methods, flip between them, keep a result history.
- [ ] Project files (`.stackwerk`), autosave, recent projects, crash recovery.
- [ ] Command palette, customizable shortcuts, context menus, tooltips with
      short explanations, inline help.
- [ ] Onboarding: first-start tour and a built-in synthetic demo stack.
- [ ] Accessibility: full keyboard operation, screen-reader labels, WCAG AA
      contrast, reduced motion.
- [x] Settings: language, theme, memory budget, scratch folder,
      export defaults.
- [ ] ✋ Usability review with the maintainer.

### M7 – Retouching → v0.8.0

Goal: fix halos, ghosting and missing details by hand in seconds.

- [ ] Retouch mode: paint from any source frame or another rendered result
      onto the output.
- [ ] Brush: size, hardness, opacity, flow, pen pressure, eraser; source
      picker with "sharpest frame under the cursor".
- [ ] Live loupe of the chosen source under the cursor; before/after.
- [ ] Non-destructive retouch layer saved in the project; unlimited undo/redo.
- [ ] Tests: deterministic brush-engine unit tests; E2E retouch flow.

### M8 – Workflow and automation → v0.9.0

Goal: process many stacks without babysitting.

- [ ] Batch queue: several stacks, settings per stack, background processing,
      notification when done.
- [ ] Automatic stack detection in a folder (time gaps, focus-distance resets,
      exposure changes).
- [ ] Sub-stacks (stack of stacks) with overlap for very deep stacks
      (hundreds of frames).
- [ ] Watch folder: stack automatically when new frames arrive.
- [ ] CLI parity: every app function headless, JSON progress output, exit
      codes, documented.
- [ ] Photo-editor hand-over: accept files from the command line, "Open with"
      and external-editor hand-offs, write the result next to the sources;
      file association for `.stackwerk`.
- [ ] Output naming templates and metadata options.

### M9 – Extras → v0.10.0

- [ ] Depth-map export (16-bit PNG/TIFF).
- [ ] 3D view of the depth map and parallax ("rocking") animation export as
      MP4, GIF or WebP.
- [ ] Focus-bracketing calculator: number of shots and step size for a given
      magnification and aperture (pure calculation, no device control).
- [ ] In-app update check via GitHub Releases (notification only, no
      telemetry, can be switched off).
- [ ] HEIF/HEIC input, if decided (D3).

### M10 – Documentation, website and hardening → v0.11.0, v1.0.0-rc.1

- [ ] Complete user guide in English: every feature with detailed text,
      screenshots and short videos/GIFs generated by Playwright from the demo
      stack.
- [ ] Final README: hero image, feature overview, animated demo, download
      table per OS, notes for unsigned builds, FAQ.
- [ ] **GitHub Pages website** (VitePress): landing page with hero, before/after
      slider, feature sections, gallery, download buttons with OS detection
      pointing to the latest release, docs, changelog, disclaimer banner until
      1.0.0; deployed by `pages.yml`.
- [ ] Hardening: fuzzing campaign, soak test with 500 frames, low-memory tests,
      Electron security review, dependency audit.
- [ ] Final UX and performance audit.
- [ ] Optional GPU backend (wgpu, WGSL) for warping, pyramids, focus
      measures and blending, only if the performance audit asks for it;
      automatic CPU fallback; CPU/GPU parity within the quality gates. (Moved
      from M5 on 2026-12-13: the maintainer puts result quality before speed,
      and the CPU path stacks the 60-frame reference stack in 1.7–2.5
      minutes.)
- [ ] v1.0.0-rc.1; ✋ maintainer acceptance test with own stacks.

### M11 – Version 1.0.0

- [ ] Remove the disclaimer from README, website, app and release template.
- [ ] Release v1.0.0 with all 31 assets; announce on the website.

## 10. File format matrix

| Format                                                | Read | Write           | Notes                                                        |
| ----------------------------------------------------- | ---- | --------------- | ------------------------------------------------------------ |
| RAW (ARW, CR2, CR3, NEF, RAF, ORF, RW2, PEF and more) | M1   | –               | Neutral decode via LibRaw; no RAW editing                    |
| DNG                                                   | M1   | M1              | Writes linear (demosaiced) DNG for RAW-based stacks          |
| TIFF 8/16-bit, 32-bit float, BigTIFF                  | M1   | M1              | Default output: 16-bit TIFF, Deflate                         |
| JPEG                                                  | M1   | M1              | Quality and subsampling selectable                           |
| PNG 8/16-bit                                          | M1   | M1              |                                                              |
| WebP                                                  | M1   | M9 (animations) |                                                              |
| HEIF/HEIC                                             | D3   | –               | Open decision                                                |
| ICC profiles                                          | M1   | M1              | Read and embed                                               |
| EXIF / XMP                                            | M1   | M1              | Copied from reference frame; personal fields can be stripped |
| `.stackwerk` project                                  | M6   | M6              | JSON with relative paths, retouch layers                     |
| Depth map                                             | –    | M3 / M9         | 16-bit                                                       |
| MP4 / GIF animation                                   | –    | M9              | Parallax animation                                           |

## 11. Requirements traceability

| #   | Requirement                                                         | Where                                    |
| --- | ------------------------------------------------------------------- | ---------------------------------------- |
| R1  | Free, original focus-stacking tool, written from scratch            | §2, CLAUDE.md §3.1, `docs/PROVENANCE.md` |
| R2  | Runs everywhere (Windows, macOS, Linux; x64 and arm64)              | §3, §7                                   |
| R3  | Best possible image quality                                         | §2, §6.3, M1–M3                          |
| R4  | High performance of the tool and the rendering                      | §4, §6, M5                               |
| R5  | User-friendly, modern UI                                            | M4, M6, M7                               |
| R6  | Stacking only, no RAW editor                                        | §1, §2                                   |
| R7  | 100 % testing of all functions                                      | §5                                       |
| R8  | Clean README with explanations, screenshots and videos              | M0, M4, M10                              |
| R9  | Commits, pushes, CI and releases triggered autonomously             | CLAUDE.md §2, §5, §6                     |
| R10 | Local clone kept in sync; only the newest version installed locally | M0 (`install-latest-macos.sh`)           |
| R11 | Releases in all common formats (31 assets)                          | §7                                       |
| R12 | Disclaimer until v1.0.0                                             | CLAUDE.md §3.3, M0, M11                  |
| R13 | GitHub Pages website                                                | M10                                      |
| R14 | Bilingual UI (German/English), switchable, system default           | M0, §5                                   |
| R15 | Own SVG icon used everywhere                                        | M0                                       |
| R16 | Electron with secure settings, single instance, clean quit          | M0                                       |
| R17 | Documentation, README, changelog and release notes in English       | CLAUDE.md §4                             |
| R18 | Detailed documentation with screenshots for every release           | §5.2, M10                                |
| R19 | E2E tests on Windows, macOS and Linux in CI                         | §5.1                                     |
| R20 | Everything on GitHub anonymized                                     | CLAUDE.md §3.2, §5.1                     |

## 12. Risks and open decisions

### 12.1 Open decisions (defaults apply until the maintainer decides)

| #   | Decision                                                                                                   | Default                                                            |
| --- | ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| D1  | License                                                                                                    | **Decided (2026-12-12): MIT**                                      |
| D2  | Code signing (Apple Developer ID about 99 USD/year for notarization; free open-source signing for Windows) | None; macOS ad-hoc signed; README explains the first-start warning |
| D3  | HEIF/HEIC input                                                                                            | Deferred                                                           |
| D4  | Store channels (Flathub, Snap Store, winget, Homebrew)                                                     | GitHub Releases only                                               |
| D5  | Photos of the maintainer in public docs or on the website                                                  | No; synthetic demo stack only                                      |
| D6  | Background auto-update on the maintainer's Mac in addition to the post-release install                     | Post-release install only                                          |

### 12.2 Risks

| Risk                                              | Mitigation                                                                                                             |
| ------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| Very large stacks exhaust memory                  | Streaming tiles, memory budget, scratch spill (M1, M5)                                                                 |
| GPU driver differences                            | CPU fallback, parity tests with tolerance, software adapters in CI                                                     |
| 100 % coverage of GPU and platform code           | Software GPU adapters on CI (lavapipe, WARP), coverage merged across OS                                                |
| Unsigned builds trigger OS warnings               | Clear README instructions; D2                                                                                          |
| arm64 runners or the Snap Store unavailable in CI | Retry, separate snap workflow, asset-count check catches gaps                                                          |
| New camera models need newer RAW support          | Track LibRaw releases; Dependabot                                                                                      |
| Patent-encumbered methods                         | Prefer long-established published methods; check status before implementing newer ones; record in `docs/PROVENANCE.md` |

## 13. Roadmap changelog

| Date       | Change                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 2026-12-12 | First version: vision, technology decision, architecture, quality gates, budgets, 31-asset release matrix, milestones M0–M11, open decisions.                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| 2026-12-12 | M0 done: v0.1.0 released with all 31 assets (CI green on Windows, macOS and Linux, 100 % merged coverage, smoke tests of every package) and installed locally. Next: M1.                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| 2026-12-12 | M1 done: image core, decoders and encoders (TIFF, JPEG, PNG, WebP, RAW/DNG via LibRaw), metadata, color management, quality lab, benchmarks with a 10 % gate, fuzzing (three findings fixed), CLI `info`/`convert`/`benchmark`; reference stack decode measured; v0.2.0 released. Next: M2.                                                                                                                                                                                                                                                                                                                   |
| 2026-12-13 | v0.2.0 was not published (Linux arm64 build error, fixed); M1 shipped as v0.2.1.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| 2026-12-13 | M2 done: frame alignment (order, reference, phase correlation, Fourier–Mellin, ECC with four motion models, chaining with drift control, exposure, lateral chromatic aberration, borders, per-frame report with outlier flags), CLI `align`; accuracy gates green at 960 × 720; quality-lab defocus model corrected; the reference stack aligns without flags in 106 s; v0.3.0 released. Next: M3.                                                                                                                                                                                                            |
| 2026-12-13 | M3 done: focus-measure library (LoG energy chosen by benchmark), Depth Map, Pyramid and Weighted fusion with noise and highlight protection, presets, 16-bit depth map, CLI `stack`; quality baselines per scene and method; reference stack fused with all three methods (judgment by the maintainer pending); v0.4.0 released. Next: M4.                                                                                                                                                                                                                                                                    |
| 2026-12-13 | M4 done: shared pipeline with progress and cancellation, engine jobs, import by dialog and drag and drop, filmstrip, viewer with full-resolution tiles, inspector with presets, export dialog, bilingual error messages and a log file, synthetic demo stack (`stackwerk demo`), end-to-end tests of the complete flow on three systems, stacking guide; v0.5.0 released. Next: M5.                                                                                                                                                                                                                           |
| 2026-12-13 | M5 done: one streaming pass for alignment and fusion with frames decoded ahead, memory budget (CLI `--memory`, app: a quarter of the memory), lean and parallel filters, fusion, resampling, color conversion and TIFF export with unchanged results, proxy previews of other settings within a second, reuse of the alignment and a lossless frame cache for new renders, profiling guide, fusion benchmarks and end-to-end timings in CI, final budgets in §6. The reference stack takes 105–149 s within 4 GB. The GPU backend moves to M10 as optional (quality before speed). v0.6.0 released. Next: M6. |
