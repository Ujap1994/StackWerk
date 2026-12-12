#!/usr/bin/env node
/**
 * Builds the `stackwerk` command-line tool for one target and packs it into
 * apps/desktop/release/stackwerk-cli-<version>-<os>-<arch>.(tar.gz|zip).
 *
 * Usage: node scripts/package-cli.mjs --target <rust-triple>
 */
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { target } from './lib/targets.mjs';

const root = resolve(import.meta.dirname, '..');
const { values } = parseArgs({ options: { target: { type: 'string' } } });
if (values.target === undefined) {
  console.error('usage: package-cli.mjs --target <rust-triple>');
  process.exit(2);
}
const { os, arch } = target(values.target);
const version = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8')).version;
const windows = os === 'win';
const binary = windows ? 'stackwerk.exe' : 'stackwerk';

execFileSync('cargo', ['build', '-p', 'stackwerk-cli', '--release', '--target', values.target], {
  cwd: root,
  stdio: 'inherit',
});

const name = `stackwerk-cli-${version}-${os}-${arch}`;
const releaseDir = join(root, 'apps', 'desktop', 'release');
const staging = join(releaseDir, name);
rmSync(staging, { recursive: true, force: true });
mkdirSync(staging, { recursive: true });
copyFileSync(join(root, 'target', values.target, 'release', binary), join(staging, binary));
for (const file of ['LICENSE', 'THIRD_PARTY_NOTICES.md']) {
  copyFileSync(join(root, file), join(staging, file));
}

const archiveName = windows ? `${name}.zip` : `${name}.tar.gz`;
// Relative names only: GNU tar would read "C:\\…" as a remote host. On
// Windows, use the system bsdtar (it writes zip files with -a).
const tar = windows ? join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe') : 'tar';
const args = windows ? ['-a', '-cf', archiveName, name] : ['-czf', archiveName, name];
execFileSync(tar, args, { cwd: releaseDir, stdio: 'inherit' });
rmSync(staging, { recursive: true, force: true });
console.log(`✓ ${join(releaseDir, archiveName)}`);
