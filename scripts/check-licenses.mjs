#!/usr/bin/env node
/**
 * Checks the licenses of every installed npm package against the policy in
 * scripts/lib/licenses.mjs. Rust dependencies are checked by `cargo deny`.
 */
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { checkLockfile } from './lib/licenses.mjs';

const root = resolve(import.meta.dirname, '..');
const lock = JSON.parse(readFileSync(join(root, 'package-lock.json'), 'utf8'));
const violations = checkLockfile(lock);
if (violations.length > 0) {
  for (const { name, version, license, shipped } of violations) {
    console.error(`✗ ${name}@${version}: ${license}${shipped ? ' (ships with the app)' : ''}`);
  }
  process.exit(1);
}
console.log(`✓ all ${Object.keys(lock.packages).length - 1} npm packages have allowed licenses`);
