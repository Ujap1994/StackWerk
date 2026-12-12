#!/usr/bin/env node
/**
 * Keeps the version in sync across package.json, apps/desktop/package.json
 * and the Rust workspace (Cargo.toml), and prepares releases.
 *
 * Usage:
 *   node scripts/version.mjs check [expected]   fail if versions differ (or differ from `expected`)
 *   node scripts/version.mjs set <version>      write a new version everywhere
 *   node scripts/version.mjs release <version>  set the version and move "Unreleased" in
 *                                               CHANGELOG.md under it (then commit and tag)
 */
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import {
  cargoVersion,
  packageVersion,
  parseVersion,
  releaseChangelog,
  setCargoVersion,
  setLockVersion,
  setPackageVersion,
} from './lib/version.mjs';

const root = resolve(import.meta.dirname, '..');
const PACKAGE_FILES = ['package.json', 'apps/desktop/package.json'];
const read = (file) => readFileSync(join(root, file), 'utf8');
const write = (file, text) => {
  writeFileSync(join(root, file), text);
};

function versions() {
  const found = Object.fromEntries(PACKAGE_FILES.map((file) => [file, packageVersion(read(file))]));
  found['Cargo.toml'] = cargoVersion(read('Cargo.toml'));
  return found;
}

function setVersion(version) {
  for (const file of PACKAGE_FILES) {
    write(file, setPackageVersion(read(file), version));
  }
  write('Cargo.toml', setCargoVersion(read('Cargo.toml'), version));
  // Only the workspace versions change in the lock files (a full
  // `npm install` would also rewrite the platform-specific packages).
  write('package-lock.json', setLockVersion(read('package-lock.json'), version, ['apps/desktop']));
  execFileSync('cargo', ['update', '--workspace', '--offline'], { cwd: root, stdio: 'inherit' });
}

const [command, argument] = process.argv.slice(2);
try {
  if (command === 'check') {
    const found = versions();
    const expected = argument === undefined ? found['package.json'] : parseVersion(argument);
    const wrong = Object.entries(found).filter(([, version]) => version !== expected);
    if (wrong.length > 0) {
      console.error(`Expected version ${expected}, but found:`);
      for (const [file, version] of wrong) console.error(`  ${file}: ${String(version)}`);
      process.exit(1);
    }
    console.log(`✓ all versions are ${expected}`);
  } else if (command === 'set') {
    const version = parseVersion(argument);
    setVersion(version);
    console.log(`✓ version set to ${version}`);
  } else if (command === 'release') {
    const version = parseVersion(argument);
    const date = new Date().toISOString().slice(0, 10);
    write('CHANGELOG.md', releaseChangelog(read('CHANGELOG.md'), version, date));
    setVersion(version);
    console.log(`✓ ${version} prepared: commit "chore(release): ${version}", then tag v${version}`);
  } else {
    console.error('usage: version.mjs check [expected] | set <version> | release <version>');
    process.exit(2);
  }
} catch (error) {
  console.error(`✗ ${error instanceof Error ? error.message : String(error)}`);
  process.exit(1);
}
