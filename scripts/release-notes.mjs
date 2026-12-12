#!/usr/bin/env node
/**
 * Prints the release notes for one version: icon, pre-release disclaimer
 * (below 1.0.0), the matching CHANGELOG.md section and a download guide.
 *
 * Usage: node scripts/release-notes.mjs <version> [--out <file>] [--allow-unreleased]
 *
 * --allow-unreleased falls back to the "Unreleased" section (test builds).
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';

import { changelogSection, releaseNotes } from './lib/release.mjs';
import { parseVersion } from './lib/version.mjs';

const root = resolve(import.meta.dirname, '..');
const { positionals, values } = parseArgs({
  allowPositionals: true,
  options: { out: { type: 'string' }, 'allow-unreleased': { type: 'boolean', default: false } },
});
const version = parseVersion(positionals[0]);
const changelog = readFileSync(join(root, 'CHANGELOG.md'), 'utf8');
const section =
  changelogSection(changelog, version) ??
  (values['allow-unreleased'] ? changelogSection(changelog, 'Unreleased') : null);
if (section === null) {
  console.error(`CHANGELOG.md has no section for ${version}`);
  process.exit(1);
}
const notes = releaseNotes(version, section);
if (values.out === undefined) {
  process.stdout.write(notes);
} else {
  writeFileSync(values.out, notes);
}
