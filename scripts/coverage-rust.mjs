#!/usr/bin/env node
/**
 * Runs the Rust tests with branch coverage and writes coverage/rust.lcov.
 * Branch coverage needs a nightly toolchain (COVERAGE_TOOLCHAIN, default
 * "nightly"). The Node-API addon is excluded here: it is a thin bridge that
 * the desktop app's integration tests load into Node.js
 * (apps/desktop/test/addon.test.ts).
 */
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');
const toolchain = process.env.COVERAGE_TOOLCHAIN ?? 'nightly';
mkdirSync(join(root, 'coverage'), { recursive: true });
const args = [
  `+${toolchain}`,
  'llvm-cov',
  '--workspace',
  '--exclude',
  'stackwerk-node',
  '--branch',
  '--lcov',
  '--output-path',
  join(root, 'coverage', 'rust.lcov'),
];
console.log(`> cargo ${args.join(' ')}`);
execFileSync('cargo', args, { cwd: root, stdio: 'inherit' });
execFileSync('cargo', [`+${toolchain}`, 'llvm-cov', 'report', '--branch', '--summary-only'], {
  cwd: root,
  stdio: 'inherit',
});
