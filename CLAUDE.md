# CLAUDE.md – StackWerk

Working instructions for Claude Code in this repository.
Read this file, `CLAUDE.local.md` (local only, never committed) and `ROADMAP.md`
before doing any work.

@CLAUDE.local.md

## 1. The project in one paragraph

StackWerk is an original, free and open-source **focus-stacking** desktop
application for macro photography on Windows, macOS and Linux (x64 and arm64).
It does one job and does it very well: import a focus stack, align it, fuse it,
retouch the result, export it. It is **not** a RAW editor: RAW files are only
decoded neutrally as input, and the result goes back to the user's own editor.
Priorities, in this order: **image quality, performance, usability, modern UI.**

## 2. The "Start" protocol

When the maintainer types **Start** (or "Weiter", "Mach weiter", "Continue"):

1. **Sync.** `git pull --rebase`. Check the latest CI runs on `main`
   (`gh run list -L 5`). If `main` is red, fixing it is the first task.
2. **Orient.** Open `ROADMAP.md` and find the first milestone with unchecked
   tasks. Tell the maintainer in two or three sentences what this session will do.
3. **Work** through that milestone's tasks in order. For every task:
   implement → write tests (unit, integration, E2E as needed; coverage stays at
   100 %) → run the full local check (`npm run check` once it exists) → update
   docs, README, CHANGELOG and ROADMAP → commit (Conventional Commits) → push.
4. **Watch CI** after each push (`gh run watch`) and fix every failure before
   continuing. Never weaken a test, threshold or gate to get green: fix the code.
5. **Milestone done →** release (section 6), verify that all 31 assets exist,
   install the newest build locally (see `CLAUDE.local.md`), tick the milestone in
   `ROADMAP.md` and add a line to the roadmap changelog.
6. **Report** to the maintainer: what is done, what they should look at or test,
   what comes next.

Stop and ask only for the open decisions listed in `ROADMAP.md` §12, for
maintainer acceptance checkpoints, or for anything that needs the maintainer's
accounts, money or hardware.

## 3. Hard rules

### 3.1 Original work and provenance (non-negotiable)

- StackWerk is written from scratch. Every algorithm is implemented from
  published scientific literature or from own design. When you implement one,
  cite its sources in `docs/PROVENANCE.md`.
- Never inspect, decompile, disassemble, trace or extract anything from any
  commercial focus-stacking product: binaries, demos, UI, assets, file formats,
  documentation or sample output. Do not open such programs, even if installed.
- Never name, compare to or reference other focus-stacking products anywhere:
  code, docs, website, commits, issues, release notes. Use our own terminology.
- No code is copied from other projects. Third-party libraries are allowed only
  as declared dependencies with a compatible license (MIT, Apache-2.0, BSD,
  ISC, Zlib, MPL-2.0; CDDL-1.0 for LibRaw). No GPL/AGPL. `cargo deny` and a
  JS license check enforce this in CI; `THIRD_PARTY_NOTICES.md` is generated.
- Open-source stacking tools may only serve as external black-box baselines in
  the benchmark suite: never linked, bundled or read as source.

### 3.2 Anonymity on GitHub (non-negotiable)

Nothing personal ever reaches GitHub: not in code, docs, screenshots, videos,
test fixtures, commit messages, issues, release notes or the website.

- No real names, e-mail addresses, home-directory paths (`/Users/<name>`,
  `C:\Users\<name>`), host names, serial numbers or GPS data.
- Commits use the GitHub `noreply` address (already configured).
- Screenshots and videos are produced by Playwright from the **synthetic demo
  stack** with neutral paths (for example `~/Pictures/StackWerk Demo`). Never
  use the maintainer's own photos in public material unless the maintainer has
  approved that exact image.
- Test fixtures are generated or self-made; strip EXIF owner, serial and GPS
  fields from any real-world sample before it is committed.
- Personal or machine-specific notes belong in `CLAUDE.local.md` (git-ignored).
- Before every push: `git diff --cached` must not contain personal data.

### 3.3 Disclaimer until v1.0.0

While the version is below 1.0.0, this disclaimer must appear at the top of the
README, as a banner on the website, in every release note, in the app's About
dialog and in a one-time notice on first start:

> **Pre-release software.** StackWerk is under active development and has not
> reached version 1.0.0. Features may change, and results and project files may
> not be compatible between versions. Keep your original images and do not rely
> on StackWerk as your only tool for important work. Provided "as is", without
> warranty of any kind.

Remove it everywhere with the 1.0.0 release, not earlier.

### 3.4 Desktop app

- Electron + Node.js (TypeScript). No "local server + browser tab".
- Single instance. Closing the main window quits the app cleanly (macOS too).
- Secure defaults: `contextIsolation: true`, `sandbox: true`,
  `nodeIntegration: false`, strict CSP, no remote content, typed IPC through the
  preload script only.
- Heavy work never runs in the main process or the renderer: the Rust engine
  runs in an Electron utility process (crash-isolated).
- UI is bilingual German/English, switchable in the app, default = system
  language. A test fails if a key is missing in either language.
- The project icon `assets/icon/stackwerk.svg` (own vector design) is used
  everywhere it can appear: app and window icon, dock/taskbar, installers,
  favicon, README, docs, release page, website.

### 3.5 Tests

- 100 % line **and** branch coverage gates for Rust (`cargo llvm-cov`) and
  TypeScript (Vitest). Coverage is merged across the three CI operating systems.
- Playwright E2E tests for every user-facing flow, in CI on Windows, macOS and
  Linux.
- Image-quality regression tests against synthetic ground truth
  (PSNR/SSIM/ΔE2000/halo metric) for every alignment and fusion method.
  Thresholds only ever get stricter.
- Performance budgets (ROADMAP §6) are benchmarks; a regression above 10 %
  fails CI.
- Mutation testing (`cargo mutants`, Stryker) runs weekly; surviving mutants
  become issues.
- Decoders are fuzzed: a corrupt file must never crash the app.

### 3.6 Hardware

StackWerk controls no hardware (no camera tethering, no focus-rail control).
If device control is ever proposed, ask the maintainer first when real-device
recordings should be made (at project start, never, or once the simulator setup
is fully green).

## 4. Language rules

- Talk to the maintainer in **German**.
- Everything people read in the repository is **English only**: README, docs,
  changelog, release notes, website, code comments, commit messages.

## 5. Commits

- Conventional Commits (`feat:`, `fix:`, `perf:`, `test:`, `docs:`, `build:`,
  `ci:`, `chore:`), small and focused, English.
- Push to `main` directly unless the maintainer asks for a pull request.
- Never force-push `main`, never rewrite published history, never delete tags or
  releases without asking.

## 6. Releases

- SemVer. A tag `vX.Y.Z` triggers `.github/workflows/release.yml`.
- Versions below 1.0.0 are published as pre-releases with the disclaimer.
- Every release has exactly the **31 assets** listed in ROADMAP §7
  (24 desktop packages, 6 CLI archives, `SHA256SUMS.txt`). The workflow checks
  the count; a release with missing assets is not done.
- Release notes: English, detailed, with screenshots of new features.
- After the release: install it locally and clean up (see `CLAUDE.local.md`).

## 7. Commands

| Purpose                                                                     | Command                                                    |
| --------------------------------------------------------------------------- | ---------------------------------------------------------- |
| Install dependencies                                                        | `npm install` then `node node_modules/electron/install.js` |
| Run the app in development                                                  | `npm run dev`                                              |
| Full local check (lint, types, licenses, privacy, tests, coverage, notices) | `npm run check`                                            |
| E2E tests (build first: `npm run build -w @stackwerk/desktop`)              | `npm run test:e2e`                                         |
| Documentation screenshots                                                   | `npm run docs:screenshots`                                 |
| Benchmarks                                                                  | _tbd (M1)_                                                 |
| Bump version and changelog                                                  | `npm run release:prepare -- <version>`                     |
| Verify the 31 assets of a release                                           | `node scripts/check-assets.mjs <version> --release`        |
| Install the newest release locally (macOS)                                  | `scripts/install-latest-macos.sh`                          |

Cargo lives in `~/.cargo/bin`; Rust coverage needs `cargo-llvm-cov` and a
nightly toolchain (`COVERAGE_TOOLCHAIN`, default `nightly`).
