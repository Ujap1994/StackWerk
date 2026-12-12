#!/usr/bin/env node
/**
 * Decodes a private reference stack with the release build of the
 * command-line tool and stores the timings in the git-ignored folder
 * `private/` (never committed).
 *
 * Usage: STACKWERK_REFERENCE_STACK=<folder> node scripts/reference-stack.mjs [--half-size]
 */
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const stack = process.env.STACKWERK_REFERENCE_STACK;
if (stack === undefined || stack === '') {
  console.error('Set STACKWERK_REFERENCE_STACK to the folder of the reference stack.');
  process.exit(2);
}
execFileSync('cargo', ['build', '--release', '-p', 'stackwerk-cli'], {
  cwd: root,
  stdio: 'inherit',
});
const binary = join(
  root,
  'target',
  'release',
  process.platform === 'win32' ? 'stackwerk.exe' : 'stackwerk',
);
const extra = process.argv.slice(2);
const json = execFileSync(binary, ['benchmark', 'decode', '--json', ...extra, stack], {
  encoding: 'utf8',
  maxBuffer: 64 * 1024 * 1024,
});
const result = JSON.parse(json);
const out = join(root, 'private');
mkdirSync(out, { recursive: true });
const date = new Date().toISOString().slice(0, 10);
const file = join(
  out,
  `reference-decode-${date}${extra.includes('--half-size') ? '-half' : ''}.json`,
);
writeFileSync(file, `${JSON.stringify(result, null, 2)}\n`);
console.log(
  `${result.files} frames in ${result.totalSeconds.toFixed(1)} s ` +
    `(${result.meanSeconds.toFixed(2)} s per frame, peak ${result.peakMegabytes.toFixed(0)} MB) → ${file}`,
);
