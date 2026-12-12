# Contributing to StackWerk

Thank you for your interest in StackWerk! This guide explains how the project
is built and what a contribution needs before it can be merged.

## Ground rules

- **Original work only.** StackWerk is written from scratch. Algorithms are
  implemented from published scientific literature or from own design, and
  every source is cited in [`docs/PROVENANCE.md`](docs/PROVENANCE.md). Do not
  copy code from other projects, and do not study, decompile or reproduce
  commercial software.
- **Compatible licenses only.** Third-party libraries must be declared
  dependencies under MIT, Apache-2.0, BSD, ISC, Zlib, MPL-2.0 (or CDDL-1.0 for
  LibRaw). GPL and AGPL dependencies are not accepted. CI enforces this.
- **No personal data.** Never commit real names, e-mail addresses, home
  directory paths, host names, camera serial numbers or GPS data. Test images
  must be generated or self-made with personal EXIF fields removed.
- **English** for everything in the repository: code, comments, docs, commit
  messages. The user interface is bilingual (English and German); every UI
  string needs both languages.

## Development setup

You need:

- [Node.js](https://nodejs.org/) 24 (with npm 11),
- [Rust](https://rustup.rs/) (the version is pinned in `rust-toolchain.toml`),
- a C++ compiler (LibRaw is built from the `third_party/libraw` submodule;
  clone with `--recursive` or run `git submodule update --init`),
- for coverage reports: `cargo install cargo-llvm-cov` and a nightly toolchain
  (`rustup toolchain install nightly --component llvm-tools-preview`).

```bash
npm install          # installs dependencies and the Git hooks
npm run dev          # builds the engine and starts the app in development mode
npm run check        # everything CI checks: lint, types, tests, 100 % coverage
npm run test:e2e     # end-to-end tests of the built app (Playwright)
```

## What every change needs

- Tests: unit and integration tests, plus Playwright end-to-end tests for
  user-facing flows. **Line and branch coverage stays at 100 %** for Rust and
  TypeScript.
- Image-quality and performance gates stay green. Thresholds only ever get
  stricter.
- Documentation, `CHANGELOG.md` (under "Unreleased") and screenshots are
  updated together with the code.
- [Conventional Commits](https://www.conventionalcommits.org/) in English, for
  example `feat: pyramid fusion` or `fix(io): read tiled TIFF files`.
  The commit hook checks the format.

## Project layout

| Path                 | Content                                                        |
| -------------------- | -------------------------------------------------------------- |
| `apps/desktop/`      | Electron app: main process, preload, engine host, React UI     |
| `crates/`            | Rust workspace: engine core, Node.js addon, command-line tool  |
| `assets/icon/`       | The project icon (SVG master)                                  |
| `docs/`              | Documentation site (VitePress), provenance, architecture notes |
| `scripts/`           | Build, icon, version, release and install scripts              |
| `.github/workflows/` | CI and release pipelines                                       |

## Reporting bugs and ideas

Please open an issue with your operating system, the StackWerk version and the
steps to reproduce the problem. Security problems go through the private
process described in [`SECURITY.md`](SECURITY.md).
