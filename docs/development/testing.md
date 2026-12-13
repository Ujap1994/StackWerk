# Testing and quality gates

Every change must keep all gates green. Thresholds only ever get stricter.

## Test layers

| Layer                                                  | Tool                           | Where                                           |
| ------------------------------------------------------ | ------------------------------ | ----------------------------------------------- |
| Rust unit and integration tests                        | `cargo test`                   | `crates/*/src`, `crates/*/tests`                |
| TypeScript unit tests (main, preload, engine host, UI) | Vitest, Testing Library, jsdom | `apps/desktop/src/**/*.test.ts(x)`              |
| Integration test of the real native addon in Node.js   | Vitest                         | `apps/desktop/test/addon.test.ts`               |
| Script and tooling tests                               | `node:test`                    | `scripts/lib/*.test.mjs`, `tools/**/*.test.mjs` |
| End-to-end tests of the built app                      | Playwright for Electron        | `apps/desktop/e2e`                              |

The alignment is measured against synthetic ground truth from the quality
lab (accuracy gates, noise and flicker robustness, chromatic aberration) and
with property tests on random transforms; see the
[quality lab](quality-lab.md#alignment-accuracy). These crates and the lab
are compiled with optimization even in test builds, so the realistic stacks
take seconds, not minutes. The accuracy gates are
skipped in the instrumented coverage run and run on their own as
`npm run test:quality` (part of `npm run check` and of CI on every system).

Test images are self-made: small TIFF, PNG, JPEG and WebP files are written
by the tests themselves (including hand-built tiled TIFFs), and RAW decoding
is tested with synthetic DNG files (an RGGB mosaic with a known color matrix).
No photographs of people or private scenes are used. The decoders also run
on thousands of randomly corrupted files and must never panic.

The main process is tested against a fake `electron` module
(`apps/desktop/test/electron-mock.ts`), so every branch of the window, menu,
security and engine-manager code runs in plain Node.js. The end-to-end tests
then check the same behavior in the real app: first-start notice, language
switching, About dialog, single instance, quitting, the sandbox and the
Content Security Policy, and the automatic restart of a crashed engine.

## Coverage: 100 % lines and branches

| Part       | Tool                                       | Report                            |
| ---------- | ------------------------------------------ | --------------------------------- |
| Rust       | `cargo llvm-cov --branch` (nightly)        | `coverage/rust.lcov`              |
| TypeScript | Vitest with V8 coverage                    | `apps/desktop/coverage/lcov.info` |
| Scripts    | `node --test --experimental-test-coverage` | `coverage/scripts.lcov`           |

Each tool enforces 100 % on its own. In CI the reports of Windows, macOS and
Linux are additionally merged by `scripts/coverage-gate.mjs`, so code that only
runs on one platform still counts as covered.

Exclusions are few and explicit:

- the three entry files (`src/main/index.ts`, `src/engine-host/index.ts`,
  `src/renderer/src/main.tsx`) only call tested start functions and run in
  every end-to-end test;
- the Node-API bridge `crates/stackwerk-node` contains no logic of its own;
  the integration test loads the real addon into Node.js.

## Other gates

| Gate                           | Command                                                                                  |
| ------------------------------ | ---------------------------------------------------------------------------------------- |
| Formatting                     | `prettier --check .`, `cargo fmt --check`                                                |
| Lint                           | ESLint (strict, type-checked), Clippy (`-D warnings`, pedantic), Stylelint, markdownlint |
| Types                          | `tsc --noEmit` (strict)                                                                  |
| i18n                           | Key-set and placeholder comparison (unit test) and `stackwerk/no-literal-ui-text`        |
| Licenses                       | `cargo deny`, `npm run licenses`                                                         |
| Personal data                  | `npm run privacy` (and on every commit)                                                  |
| Third-party notices up to date | `npm run notices -- --check`                                                             |
| Workflows                      | `actionlint`                                                                             |

## Benchmarks

`npm run bench` runs the engine benchmarks (criterion) in
`crates/stackwerk-lab/benches/engine.rs`: decoding and encoding the
supported formats, color conversion, the stack generator, SSIM, alignment,
resampling and every fusion method. Each
timing is divided by a fixed `calibration` workload measured in the same run,
which makes results from different machines comparable. The results are
written to `benchmarks/latest.json`.

Timing ratios still differ between CPU models (a JPEG decoder is relatively
faster on one processor than on another), so `benchmarks/baseline.json` keeps
one baseline per machine type (platform and CPU model). The **Performance**
job in CI runs `npm run bench:check`: on a machine type with a baseline, any
benchmark that becomes more than 10 % slower fails the build; a new machine
type is reported and can be added with `node scripts/bench.mjs --record`.
Baselines are only updated on purpose, together with the change that made a
benchmark faster.

End-to-end budgets on real stacks (ROADMAP §6) are measured on the reference
machine with `stackwerk benchmark decode` and `stackwerk stack`; see
[Profiling and performance](./profiling.md).

## Fuzzing

`fuzz/` holds [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) targets:
`decode` (every decoder, formats detected by content), `raw` (LibRaw behind
StackWerk's wrapper) and `metadata` (EXIF parsing and rewriting). They start
from small, self-made seed files in `fuzz/seeds/`. The **Weekly** workflow
runs each target for ten minutes in the release configuration that ships
(`cargo fuzz run -O`) and keeps any crash as an artifact. Inputs found by
fuzzing become regression tests in `crates/stackwerk-io/tests/fuzz-regressions/`.

```bash
cd fuzz
mkdir -p corpus/decode && cp seeds/decode/* corpus/decode/
cargo +nightly fuzz run -O decode corpus/decode -- -max_total_time=60
```

Image-quality and performance gates for alignment and fusion join with
milestones M2 and M3; mutation testing joins the weekly workflow later.
