#!/usr/bin/env node
/**
 * Scans the repository for personal data before it can reach GitHub
 * (CLAUDE.md §3.2).
 *
 * Usage:
 *   node scripts/check-personal-data.mjs            all tracked files
 *   node scripts/check-personal-data.mjs --staged   the staged versions of changed files
 *
 * Extra terms (names, host names, serial numbers) can be listed in the
 * git-ignored file `.personal-data-denylist`, one per line.
 */
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { isBinary, parseDenyList, scanText } from './lib/privacy.mjs';

const root = resolve(import.meta.dirname, '..');
const staged = process.argv.includes('--staged');
const git = (args, encoding = 'utf8') =>
  execFileSync('git', args, { cwd: root, encoding, maxBuffer: 256 * 1024 * 1024 });

const denyFile = join(root, '.personal-data-denylist');
const denyTerms = existsSync(denyFile) ? parseDenyList(readFileSync(denyFile, 'utf8')) : [];

/** The scanner's own tests consist of synthetic examples of what it must find. */
const EXEMPT = new Set(['package-lock.json', 'scripts/lib/privacy.test.mjs']);

const files = (
  staged
    ? git(['diff', '--cached', '--name-only', '--diff-filter=ACMR', '-z'])
    : git(['ls-files', '-z'])
)
  .split('\0')
  .filter((file) => file !== '' && !EXEMPT.has(file))
  // Git submodules (third_party/*) are folders with their own history.
  .filter((file) => !(existsSync(join(root, file)) && statSync(join(root, file)).isDirectory()));

const findings = [];
for (const file of files) {
  const buffer = staged
    ? git(['show', `:${file}`], 'buffer')
    : existsSync(join(root, file))
      ? readFileSync(join(root, file))
      : Buffer.alloc(0);
  if (!isBinary(buffer)) {
    findings.push(...scanText(file, buffer.toString('utf8'), denyTerms));
  }
}

if (findings.length > 0) {
  for (const { file, line, kind, match } of findings) {
    console.error(`✗ ${file}:${line}: ${kind} "${match}"`);
  }
  process.exit(1);
}
console.log(`✓ no personal data in ${files.length} ${staged ? 'staged' : 'tracked'} files`);
