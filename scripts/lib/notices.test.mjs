import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { LICENSE_FILE, libRawVersion, renderNotices, shippedCrates } from './notices.mjs';

const metadata = {
  workspace_members: ['core', 'cli'],
  packages: [
    { id: 'core', name: 'stackwerk-core', version: '0.1.0', manifest_path: '/w/core/Cargo.toml' },
    { id: 'cli', name: 'stackwerk-cli', version: '0.1.0', manifest_path: '/w/cli/Cargo.toml' },
    {
      id: 'serde',
      name: 'serde',
      version: '1.0.0',
      license: 'MIT OR Apache-2.0',
      repository: 'https://example.com/serde',
      manifest_path: '/r/serde/Cargo.toml',
    },
    { id: 'itoa', name: 'itoa', version: '1.0.0', manifest_path: 'C:\\r\\itoa\\Cargo.toml' },
    {
      id: 'proptest',
      name: 'proptest',
      version: '1.0.0',
      license: 'MIT',
      manifest_path: '/r/p/Cargo.toml',
    },
    { id: 'cc', name: 'cc', version: '1.0.0', license: 'MIT', manifest_path: '/r/cc/Cargo.toml' },
  ],
  resolve: {
    nodes: [
      {
        id: 'core',
        deps: [
          { pkg: 'serde', dep_kinds: [{ kind: null }] },
          { pkg: 'proptest', dep_kinds: [{ kind: 'dev' }] },
        ],
      },
      {
        id: 'cli',
        deps: [
          { pkg: 'core', dep_kinds: [{ kind: null }] },
          { pkg: 'serde', dep_kinds: [{ kind: null }] },
          { pkg: 'cc', dep_kinds: [{ kind: 'build' }] },
        ],
      },
      { id: 'serde', deps: [{ pkg: 'itoa', dep_kinds: [{ kind: 'build' }, { kind: null }] }] },
      { id: 'itoa', deps: [] },
      { id: 'proptest', deps: [] },
      { id: 'cc', deps: [] },
    ],
  },
};

describe('shippedCrates', () => {
  it('follows normal dependencies only and skips workspace crates', () => {
    assert.deepEqual(shippedCrates(metadata), [
      {
        name: 'serde',
        version: '1.0.0',
        license: 'MIT OR Apache-2.0',
        repository: 'https://example.com/serde',
        dir: '/r/serde',
        kind: 'Rust crate',
      },
      {
        name: 'itoa',
        version: '1.0.0',
        license: '(see license text)',
        repository: '',
        dir: 'C:\\r\\itoa',
        kind: 'Rust crate',
      },
    ]);
  });
});

describe('renderNotices', () => {
  it('lists components and prints identical texts once', () => {
    const text = renderNotices([
      {
        name: 'b',
        version: '2',
        license: 'MIT',
        repository: '',
        kind: 'npm package',
        texts: ['MIT text\r\n  '],
      },
      {
        name: 'A',
        version: '1',
        license: 'MIT',
        repository: 'https://example.com/a',
        kind: 'Rust crate',
        texts: ['MIT text'],
      },
      {
        name: 'c',
        version: '3',
        license: 'ISC',
        repository: '',
        kind: 'npm package',
        texts: ['', 'has ``` fence'],
      },
      { name: 'd', version: '4', license: 'Zlib', repository: '', kind: 'npm package', texts: [] },
    ]);
    assert.match(
      text,
      /\| \[A\]\(https:\/\/example\.com\/a\) \| 1 \| MIT \| Rust crate \|\n\| b \| 2 \| MIT \| npm package \|/u,
    );
    assert.match(text, /### A 1, b 2\n\n```text\nMIT text\n```/u);
    assert.match(text, /### c 3\n\n```text\nhas ''' fence\n```/u);
    assert.match(text, /### d 4\n\n```text\nLicense: Zlib\n```/u);
  });

  it('recognizes license files', () => {
    for (const name of [
      'LICENSE',
      'license.md',
      'LICENSE-MIT',
      'LICENCE.txt',
      'COPYING',
      'NOTICE',
    ]) {
      assert.ok(LICENSE_FILE.test(name), name);
    }
    assert.ok(!LICENSE_FILE.test('README.md'));
  });
});

describe('libRawVersion', () => {
  it('reads the version defines', () => {
    const header =
      '#define LIBRAW_MAJOR_VERSION 0\n#define LIBRAW_MINOR_VERSION 22\n#define LIBRAW_PATCH_VERSION 3\n';
    assert.equal(libRawVersion(header), '0.22.3');
    assert.equal(libRawVersion('#define LIBRAW_MAJOR_VERSION 0'), null);
  });
});
