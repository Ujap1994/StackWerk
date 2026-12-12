import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import {
  cargoVersion,
  packageVersion,
  parseVersion,
  releaseChangelog,
  setCargoVersion,
  setLockVersion,
  setPackageVersion,
} from './version.mjs';

const CARGO =
  '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "0.0.0"\nedition = "2024"\n\n[dependencies]\nversion = "9"\n';

describe('manifests', () => {
  it('reads and writes package.json versions', () => {
    const text = setPackageVersion('{"name":"x","version":"0.0.0"}', '0.1.0');
    assert.equal(text, '{\n  "name": "x",\n  "version": "0.1.0"\n}\n');
    assert.equal(packageVersion(text), '0.1.0');
  });

  it('reads and writes the Cargo workspace version only', () => {
    assert.equal(cargoVersion(CARGO), '0.0.0');
    const updated = setCargoVersion(CARGO, '0.1.0');
    assert.equal(cargoVersion(updated), '0.1.0');
    assert.ok(updated.includes('[dependencies]\nversion = "9"'));
    assert.equal(cargoVersion('[package]\nversion = "1.0.0"'), undefined);
    assert.throws(() => setCargoVersion('[package]\n', '1.0.0'), /no \[workspace.package\]/u);
  });

  it('updates the root and workspace entries of package-lock.json only', () => {
    const lock = JSON.stringify({
      version: '0.0.0',
      packages: {
        '': { version: '0.0.0' },
        'apps/a': { version: '0.0.0' },
        'node_modules/x': { version: '0.0.0' },
      },
    });
    const updated = JSON.parse(setLockVersion(lock, '0.1.0', ['apps/a']));
    assert.equal(updated.version, '0.1.0');
    assert.equal(updated.packages[''].version, '0.1.0');
    assert.equal(updated.packages['apps/a'].version, '0.1.0');
    assert.equal(updated.packages['node_modules/x'].version, '0.0.0');
    assert.throws(() => setLockVersion(lock, '0.1.0', ['apps/b']), /no entry "apps\/b"/u);
    assert.throws(() => setLockVersion('{}', '0.1.0', []), /no entry ""/u);
  });

  it('validates versions', () => {
    assert.equal(parseVersion('v0.1.0'), '0.1.0');
    assert.equal(parseVersion('1.0.0-rc.1'), '1.0.0-rc.1');
    assert.throws(() => parseVersion('1.0'), /not a version: "1.0"/u);
    assert.throws(() => parseVersion(undefined), /not a version: "undefined"/u);
  });
});

const FIRST = `# Changelog

## [Unreleased]

### Added

- Everything.

[Unreleased]: https://github.com/Ujap1994/StackWerk/commits/main
`;

describe('releaseChangelog', () => {
  it('turns the first Unreleased section into a release', () => {
    assert.equal(
      releaseChangelog(FIRST, '0.1.0', '2026-12-12'),
      `# Changelog

## [Unreleased]

## [0.1.0] - 2026-12-12

### Added

- Everything.

[Unreleased]: https://github.com/Ujap1994/StackWerk/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Ujap1994/StackWerk/releases/tag/v0.1.0
`,
    );
  });

  it('links later releases to the previous one', () => {
    const released = releaseChangelog(FIRST, '0.1.0', '2026-12-12').replace(
      '## [Unreleased]\n',
      '## [Unreleased]\n\n### Fixed\n\n- A bug.\n',
    );
    const next = releaseChangelog(released, '0.1.1', '2026-12-20');
    assert.match(
      next,
      /## \[Unreleased\]\n\n## \[0\.1\.1\] - 2026-12-20\n\n### Fixed\n\n- A bug\.\n\n## \[0\.1\.0\]/u,
    );
    assert.match(
      next,
      /\[Unreleased\]: .*compare\/v0\.1\.1\.\.\.HEAD\n\[0\.1\.1\]: .*compare\/v0\.1\.0\.\.\.v0\.1\.1\n\[0\.1\.0\]: /u,
    );
  });

  it('works without link definitions', () => {
    const text = releaseChangelog('# C\n\n## [Unreleased]\n\n- X.\n', '1.0.0', '2027-01-01');
    assert.ok(
      text.endsWith(
        '- X.\n\n[Unreleased]: https://github.com/Ujap1994/StackWerk/compare/v1.0.0...HEAD\n[1.0.0]: https://github.com/Ujap1994/StackWerk/releases/tag/v1.0.0\n',
      ),
    );
  });

  it('refuses empty or missing sections', () => {
    assert.throws(
      () => releaseChangelog('# C\n\n## [Unreleased]\n\n## [0.1.0]\n', '0.2.0', 'd'),
      /empty/u,
    );
    assert.throws(() => releaseChangelog('# C\n', '0.2.0', 'd'), /no "## \[Unreleased\]"/u);
  });
});
