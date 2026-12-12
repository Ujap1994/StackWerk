import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import {
  absoluteLinks,
  changelogSection,
  checkAssets,
  DISCLAIMER,
  expectedAssets,
  isPrerelease,
  normalizeAssetName,
  releaseNotes,
} from './release.mjs';

describe('assets', () => {
  it('lists exactly 31 unique assets', () => {
    const assets = expectedAssets('0.1.0');
    assert.equal(assets.length, 31);
    assert.equal(new Set(assets).size, 31);
    assert.equal(assets.filter((name) => name.startsWith('StackWerk-')).length, 24);
    assert.equal(assets.filter((name) => name.startsWith('stackwerk-cli-')).length, 6);
    assert.ok(assets.includes('StackWerk-0.1.0-mac-arm64.dmg'));
    assert.ok(assets.includes('stackwerk-cli-0.1.0-win-arm64.zip'));
  });

  it('reports missing and unexpected files', () => {
    const names = expectedAssets('1.0.0').filter((name) => !name.endsWith('.snap'));
    assert.deepEqual(checkAssets([...names, 'extra.txt'], '1.0.0'), {
      missing: ['StackWerk-1.0.0-linux-x64.snap', 'StackWerk-1.0.0-linux-arm64.snap'],
      unexpected: ['extra.txt'],
    });
    assert.deepEqual(checkAssets(expectedAssets('1.0.0'), '1.0.0'), {
      missing: [],
      unexpected: [],
    });
  });

  it('normalizes Linux architecture names', () => {
    assert.equal(
      normalizeAssetName('StackWerk-1.0.0-linux-amd64.deb'),
      'StackWerk-1.0.0-linux-x64.deb',
    );
    assert.equal(
      normalizeAssetName('StackWerk-1.0.0-linux-x86_64.rpm'),
      'StackWerk-1.0.0-linux-x64.rpm',
    );
    assert.equal(
      normalizeAssetName('StackWerk-1.0.0-linux-aarch64.rpm'),
      'StackWerk-1.0.0-linux-arm64.rpm',
    );
    assert.equal(normalizeAssetName('StackWerk-1.0.0-mac-x64.dmg'), 'StackWerk-1.0.0-mac-x64.dmg');
  });
});

const CHANGELOG = `# Changelog

## [Unreleased]

### Added

- Next thing.

## [0.1.0] - 2026-12-12

### Added

- First release. ![Main window](docs/public/screenshots/main.png)
- See the [guide](docs/guide/index.md) and [roadmap](#roadmap) and [site](https://example.com).

## [0.0.1] - 2026-12-01

- Old.

[Unreleased]: https://github.com/Ujap1994/StackWerk/compare/v0.1.0...HEAD
`;

describe('changelog', () => {
  it('extracts one version', () => {
    assert.match(changelogSection(CHANGELOG, '0.1.0'), /^### Added\n\n- First release/u);
    assert.equal(changelogSection(CHANGELOG, 'Unreleased'), '### Added\n\n- Next thing.');
    assert.equal(changelogSection(CHANGELOG, '0.0.1'), '- Old.');
    assert.equal(changelogSection(CHANGELOG, '9.9.9'), null);
    assert.equal(changelogSection('## [1.0.0]\n\n- Last.', '1.0.0'), '- Last.');
  });

  it('makes relative links absolute', () => {
    const text = absoluteLinks(changelogSection(CHANGELOG, '0.1.0'), 'v0.1.0');
    assert.match(
      text,
      /raw\.githubusercontent\.com\/Ujap1994\/StackWerk\/v0\.1\.0\/docs\/public\/screenshots\/main\.png/u,
    );
    assert.match(text, /github\.com\/Ujap1994\/StackWerk\/blob\/v0\.1\.0\/docs\/guide\/index\.md/u);
    assert.match(text, /\(#roadmap\)/u);
    assert.match(text, /\(https:\/\/example\.com\)/u);
  });
});

describe('release notes', () => {
  it('carry the disclaimer below 1.0.0', () => {
    assert.equal(isPrerelease('0.1.0'), true);
    assert.equal(isPrerelease('1.0.0-rc.1'), true);
    assert.equal(isPrerelease('1.0.0'), false);
    const notes = releaseNotes('0.1.0', '- Hello.');
    assert.ok(notes.includes(DISCLAIMER));
    assert.ok(notes.includes('icon-256.png'));
    assert.ok(notes.includes('`StackWerk-0.1.0-mac-universal.dmg`'));
    assert.ok(notes.endsWith('`SHA256SUMS.txt`.\n'));
    assert.ok(!releaseNotes('1.0.0', '- Final.').includes('Pre-release software'));
  });
});
