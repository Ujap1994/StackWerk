# Setup and commands

StackWerk is a monorepo: an Electron app written in TypeScript
(`apps/desktop`) and a Rust workspace for the image engine (`crates/`).

## Requirements

- [Node.js](https://nodejs.org/) 24 with npm 11 (npm workspaces; no other
  package manager is needed).
- [Rust](https://rustup.rs/) via rustup. The exact version is pinned in
  `rust-toolchain.toml` and installed automatically.
- A C++ compiler (Xcode command-line tools, Visual Studio Build Tools or
  GCC/Clang): LibRaw is compiled from source.
- For coverage reports: [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov)
  and a nightly toolchain with `llvm-tools-preview` (branch coverage is not
  stable in Rust yet).

```bash
rustup toolchain install nightly --profile minimal --component llvm-tools-preview
cargo install cargo-llvm-cov
```

## First steps

```bash
git clone --recursive https://github.com/Ujap1994/StackWerk.git
cd StackWerk                      # (existing clone: git submodule update --init)
npm install                       # dependencies and Git hooks (lefthook)
node node_modules/electron/install.js   # downloads the Electron binary
npm run dev                       # builds the engine and starts the app
```

## Commands

| Purpose                                                                           | Command                                |
| --------------------------------------------------------------------------------- | -------------------------------------- |
| Install dependencies                                                              | `npm install`                          |
| Run the app in development                                                        | `npm run dev`                          |
| Full local check (lint, types, licenses, privacy, tests, 100 % coverage, notices) | `npm run check`                        |
| Lint only (ESLint, tsc, Stylelint, markdownlint, Prettier, rustfmt, Clippy)       | `npm run lint`                         |
| Unit and integration tests                                                        | `npm test`                             |
| Coverage (Rust, scripts, TypeScript) with the merged 100 % gate                   | `npm run coverage`                     |
| End-to-end tests (after `npm run build -w @stackwerk/desktop`)                    | `npm run test:e2e`                     |
| Documentation screenshots                                                         | `npm run docs:screenshots`             |
| Documentation site (local preview)                                                | `npm run docs:dev`                     |
| Regenerate the icons from the SVG master                                          | `npm run icons`                        |
| Regenerate `THIRD_PARTY_NOTICES.md`                                               | `npm run notices`                      |
| Prepare a release (version and changelog)                                         | `npm run release:prepare -- <version>` |
| Benchmarks                                                                        | arrive with milestone M1               |

## Repository layout

| Path                           | Content                                                                 |
| ------------------------------ | ----------------------------------------------------------------------- |
| `apps/desktop/src/main`        | Electron main process: window, menu, settings, security, engine manager |
| `apps/desktop/src/preload`     | The preload script: the only bridge between UI and main process         |
| `apps/desktop/src/engine-host` | The engine host that runs in an Electron utility process                |
| `apps/desktop/src/renderer`    | The React user interface                                                |
| `apps/desktop/src/shared`      | Types, translations and settings shared by all processes                |
| `apps/desktop/e2e`             | Playwright end-to-end tests and documentation screenshots               |
| `crates/stackwerk-core`        | Engine core and its JSON request API                                    |
| `crates/stackwerk-node`        | Node-API addon that loads the engine into the app                       |
| `crates/stackwerk-cli`         | The `stackwerk` command-line tool                                       |
| `scripts/`                     | Build, coverage, license, privacy, version and release scripts          |
| `assets/icon/stackwerk.svg`    | The icon master (all raster icons are generated from it)                |

## Git hooks

`npm install` sets up [lefthook](https://github.com/evilmartians/lefthook).
Before each commit it runs ESLint, Prettier, Stylelint, markdownlint, rustfmt
and the personal-data scan on the staged files; commit messages are checked
against [Conventional Commits](https://www.conventionalcommits.org/).

You can list additional private terms (your name, host name, camera serial
numbers) in the git-ignored file `.personal-data-denylist`, one per line; the
scan then rejects any commit that contains them.
