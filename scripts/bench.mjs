#!/usr/bin/env node
/**
 * Runs the engine benchmarks, writes benchmarks/latest.json and, with
 * --check, fails if a benchmark became more than 10 % slower than in
 * benchmarks/baseline.json (timings normalized by the calibration benchmark).
 *
 * Usage: node scripts/bench.mjs [--check] [--quick]
 */
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { compare, MAX_REGRESSION, normalize, parseBencher } from './lib/bench.mjs';

const root = resolve(import.meta.dirname, '..');
const check = process.argv.includes('--check');
const quick = process.argv.includes('--quick');
const timing = quick
  ? ['--warm-up-time', '0.5', '--measurement-time', '1', '--sample-size', '10']
  : ['--warm-up-time', '2', '--measurement-time', '5', '--sample-size', '30'];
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
    ...timing,
  ],
  {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
    stdio: ['ignore', 'pipe', 'inherit'],
  },
);
const results = normalize(parseBencher(output));
const directory = join(root, 'benchmarks');
mkdirSync(directory, { recursive: true });
const report = { platform: `${process.platform}-${process.arch}`, results };
writeFileSync(join(directory, 'latest.json'), `${JSON.stringify(report, null, 2)}\n`);
for (const [name, { ns, normalized }] of Object.entries(results)) {
  console.log(
    `${name.padEnd(32)} ${(ns / 1e6).toFixed(3).padStart(10)} ms  ×${normalized.toFixed(3)}`,
  );
}
const baselineFile = join(directory, 'baseline.json');
if (check) {
  if (!existsSync(baselineFile)) {
    console.log('No benchmarks/baseline.json yet: nothing to compare.');
  } else {
    const baseline = JSON.parse(readFileSync(baselineFile, 'utf8'));
    const { regressions, unknown } = compare(results, baseline.results);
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
