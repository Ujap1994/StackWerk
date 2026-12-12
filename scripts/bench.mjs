#!/usr/bin/env node
/**
 * Runs the engine benchmarks, writes benchmarks/latest.json and, with
 * --check, fails if a benchmark became more than 10 % slower than in
 * benchmarks/baseline.json (timings normalized by the calibration benchmark).
 *
 * Usage: node scripts/bench.mjs [--check] [--record] [--quick]
 *   --record  store the results as the baseline of this machine type
 */
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { cpus } from 'node:os';
import { join, resolve } from 'node:path';

import {
  baselineFor,
  compare,
  MAX_REGRESSION,
  machineKey,
  normalize,
  parseBencher,
} from './lib/bench.mjs';

const root = resolve(import.meta.dirname, '..');
const check = process.argv.includes('--check');
const quick = process.argv.includes('--quick');
const record = process.argv.includes('--record');
const timing = quick
  ? ['--warm-up-time', '0.5', '--measurement-time', '1', '--sample-size', '10']
  : ['--warm-up-time', '2', '--measurement-time', '5', '--sample-size', '30'];
// A partially restored criterion history (CI caches) breaks its output.
rmSync(join(root, 'target', 'criterion'), { recursive: true, force: true });
const output = execFileSync(
  'cargo',
  [
    'bench',
    '-p',
    'stackwerk-lab',
    '--bench',
    'engine',
    '--',
    '--output-format',
    'bencher',
    // Criterion neither saves nor compares its own history: the comparison
    // below is the only one.
    '--discard-baseline',
    ...timing,
  ],
  {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
    env: { ...process.env, CARGO_TERM_COLOR: 'never', NO_COLOR: '1' },
  },
);
let results;
try {
  results = normalize(parseBencher(output));
} catch (error) {
  console.error(`Benchmark output:\n${output.slice(0, 4000)}`);
  throw error;
}
const directory = join(root, 'benchmarks');
mkdirSync(directory, { recursive: true });
const machine = machineKey(`${process.platform}-${process.arch}`, cpus()[0]?.model ?? 'unknown');
const report = { machine, results };
writeFileSync(join(directory, 'latest.json'), `${JSON.stringify(report, null, 2)}\n`);
for (const [name, { ns, normalized }] of Object.entries(results)) {
  console.log(
    `${name.padEnd(32)} ${(ns / 1e6).toFixed(3).padStart(10)} ms  ×${normalized.toFixed(3)}`,
  );
}
const baselineFile = join(directory, 'baseline.json');
if (check) {
  // Timing ratios differ between CPU models, so a baseline only applies to
  // the machine type it was measured on.
  const file = existsSync(baselineFile) ? JSON.parse(readFileSync(baselineFile, 'utf8')) : null;
  const baseline = baselineFor(file, machine);
  if (baseline === null) {
    console.log(`No baseline for "${machine}" in benchmarks/baseline.json: nothing to compare.`);
  } else {
    const { regressions, unknown } = compare(results, baseline);
    for (const name of unknown) console.log(`(new benchmark without baseline: ${name})`);
    for (const { name, before, after, change } of regressions) {
      console.error(
        `✗ ${name}: ×${before.toFixed(3)} → ×${after.toFixed(3)} (+${(change * 100).toFixed(1)} %)`,
      );
    }
    if (regressions.length > 0) {
      console.error(
        `✗ ${regressions.length} benchmark(s) regressed by more than ${MAX_REGRESSION * 100} %`,
      );
      process.exit(1);
    }
    console.log('✓ no benchmark regressed by more than 10 %');
  }
}
if (record) {
  const file = existsSync(baselineFile)
    ? JSON.parse(readFileSync(baselineFile, 'utf8'))
    : { baselines: {} };
  file.baselines = { ...file.baselines, [machine]: results };
  writeFileSync(baselineFile, `${JSON.stringify(file, null, 2)}\n`);
  console.log(`Recorded the baseline of "${machine}".`);
}
