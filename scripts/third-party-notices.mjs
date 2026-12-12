#!/usr/bin/env node
/**
 * Generates THIRD_PARTY_NOTICES.md from `cargo metadata` and the npm lockfile.
 *
 * Usage: node scripts/third-party-notices.mjs [--check]
 *   --check  fail if the committed file is out of date (CI)
 */
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { runtimeClosure, packageName, RUNTIME_ROOTS } from './lib/licenses.mjs';
import { LICENSE_FILE, renderNotices, shippedCrates } from './lib/notices.mjs';

const root = resolve(import.meta.dirname, '..');
const output = join(root, 'THIRD_PARTY_NOTICES.md');

function licenseTexts(dir) {
  if (!existsSync(dir)) {
    return [];
  }
  return readdirSync(dir)
    .filter((name) => LICENSE_FILE.test(name))
    .sort()
    .map((name) => readFileSync(join(dir, name), 'utf8'));
}

const metadata = JSON.parse(
  execFileSync('cargo', ['metadata', '--format-version', '1', '--locked'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
  }),
);
const crates = shippedCrates(metadata).map((crate) => ({
  ...crate,
  texts: licenseTexts(crate.dir),
}));

const lock = JSON.parse(readFileSync(join(root, 'package-lock.json'), 'utf8'));
const npmPackages = [...runtimeClosure(lock.packages, RUNTIME_ROOTS, 'apps/desktop')].map(
  (path) => ({
    name: packageName(path),
    version: lock.packages[path].version,
    license: lock.packages[path].license,
    repository: '',
    kind: 'npm package',
    texts: licenseTexts(join(root, path)),
  }),
);
const electron = lock.packages['node_modules/electron'];
const runtime = {
  name: 'electron',
  version: electron.version,
  license: electron.license,
  repository: 'https://github.com/electron/electron',
  kind: 'Application runtime',
  texts: licenseTexts(join(root, 'node_modules', 'electron')),
};

const text = renderNotices([...crates, ...npmPackages, runtime]);
if (process.argv.includes('--check')) {
  const current = existsSync(output) ? readFileSync(output, 'utf8') : '';
  if (current !== text) {
    console.error('✗ THIRD_PARTY_NOTICES.md is out of date: run "npm run notices" and commit it');
    process.exit(1);
  }
  console.log('✓ THIRD_PARTY_NOTICES.md is up to date');
} else {
  writeFileSync(output, text);
  console.log(`✓ THIRD_PARTY_NOTICES.md (${crates.length + npmPackages.length + 1} components)`);
}
