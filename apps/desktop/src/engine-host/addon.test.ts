import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { addonCandidates, findAddon, loadAddon } from './addon';

describe('native addon lookup', () => {
  it('prefers the exact build, then the universal one', () => {
    expect(addonCandidates('/n', 'darwin', 'arm64')).toEqual([
      join('/n', 'stackwerk_node.darwin-arm64.node'),
      join('/n', 'stackwerk_node.darwin-universal.node'),
    ]);
    expect(addonCandidates('/n')[0]).toBe(
      join('/n', `stackwerk_node.${process.platform}-${process.arch}.node`),
    );
  });

  it('finds an existing file or nothing', () => {
    const dir = mkdtempSync(join(tmpdir(), 'stackwerk-addon-'));
    expect(findAddon(dir)).toBeUndefined();
    const universal = join(dir, `stackwerk_node.${process.platform}-universal.node`);
    writeFileSync(universal, '');
    expect(findAddon(dir)).toBe(universal);
  });

  it('reports a missing engine', () => {
    const dir = mkdtempSync(join(tmpdir(), 'stackwerk-addon-'));
    expect(() => loadAddon(dir)).toThrow(`native engine not found in "${dir}"`);
  });
});
