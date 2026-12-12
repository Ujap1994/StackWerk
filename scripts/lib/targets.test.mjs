import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { macosVariant } from './icons.mjs';
import { hostTriple, libraryFileName, target, TARGETS } from './targets.mjs';

describe('targets', () => {
  it('covers the six release platforms', () => {
    assert.equal(Object.keys(TARGETS).length, 6);
    assert.deepEqual(target('aarch64-pc-windows-msvc'), {
      platform: 'win32',
      arch: 'arm64',
      os: 'win',
    });
    assert.throws(() => target('riscv64gc-unknown-linux-gnu'), /unsupported target/u);
  });

  it('names the native library per platform', () => {
    assert.equal(libraryFileName('win32'), 'stackwerk_node.dll');
    assert.equal(libraryFileName('darwin'), 'libstackwerk_node.dylib');
    assert.equal(libraryFileName('linux'), 'libstackwerk_node.so');
  });

  it('reads the host triple from rustc', () => {
    assert.equal(hostTriple('rustc 1.0\r\nhost: aarch64-apple-darwin\r\n'), 'aarch64-apple-darwin');
    assert.throws(() => hostTriple('nothing'), /host target/u);
  });
});

describe('icons', () => {
  it('puts the artwork on the macOS icon grid', () => {
    const svg = macosVariant('<?xml version="1.0"?>\n<svg viewBox="0 0 1024 1024"><rect/></svg>\n');
    assert.match(
      svg,
      /<svg x="100" y="100" width="824" height="824" viewBox="0 0 1024 1024"><rect\/><\/svg>/u,
    );
    assert.match(svg, /feDropShadow/u);
  });
});
