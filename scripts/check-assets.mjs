#!/usr/bin/env node
/**
 * Checks that a folder (or a published release) has exactly the 31 assets of
 * ROADMAP §7.
 *
 * Usage:
 *   node scripts/check-assets.mjs <version> <folder>
 *   node scripts/check-assets.mjs <version> --release   (asks GitHub via the gh CLI)
 *
 * Exit codes: 0 complete, 1 files missing or unexpected, 3 only snap packages
 * missing (the Snap Store was unreachable; see release-snap.yml).
 */
import { execFileSync } from 'node:child_process';
import { readdirSync } from 'node:fs';

import { checkAssets, REPOSITORY } from './lib/release.mjs';
import { parseVersion } from './lib/version.mjs';

const [versionArgument, source] = process.argv.slice(2);
if (source === undefined) {
  console.error('usage: check-assets.mjs <version> <folder> | <version> --release');
  process.exit(2);
}
const version = parseVersion(versionArgument);
const names =
  source === '--release'
    ? execFileSync(
        'gh',
        [
          'release',
          'view',
          `v${version}`,
          '-R',
          REPOSITORY,
          '--json',
          'assets',
          '-q',
          '.assets[].name',
        ],
        { encoding: 'utf8' },
      )
        .split('\n')
        .filter(Boolean)
    : readdirSync(source);
const { missing, unexpected } = checkAssets(names, version);
for (const name of missing) console.error(`✗ missing: ${name}`);
for (const name of unexpected) console.error(`✗ unexpected: ${name}`);
if (missing.length > 0 || unexpected.length > 0) {
  const onlySnaps = unexpected.length === 0 && missing.every((name) => name.endsWith('.snap'));
  process.exit(onlySnaps ? 3 : 1);
}
console.log(`✓ all 31 assets of ${version} are present`);
