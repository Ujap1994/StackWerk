/**
 * Integration test: loads the real native engine (built by
 * `npm run build:native`) into Node.js and talks to it the way the engine
 * host does.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { loadAddon } from '../src/engine-host/addon';
import { handleRequest } from '../src/engine-host/host';

const nativeDir = join(import.meta.dirname, '..', 'native');
const workspaceVersion = /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/u.exec(
  readFileSync(join(import.meta.dirname, '..', '..', '..', 'Cargo.toml'), 'utf8'),
)?.[1];

describe('native engine', () => {
  const engine = loadAddon(nativeDir) as ReturnType<typeof loadAddon> & {
    engineVersion: () => string;
  };

  it('reports the workspace version', () => {
    expect(engine.engineVersion()).toBe(workspaceVersion);
    expect(handleRequest(engine, { id: 1, method: 'engine.info' })).toMatchObject({
      id: 1,
      result: { name: 'StackWerk Engine', version: workspaceVersion },
    });
  });

  it('answers pings and errors like the Rust tests expect', () => {
    expect(handleRequest(engine, { id: 2, method: 'engine.ping', params: [1, 2] })).toMatchObject({
      id: 2,
      result: { echo: [1, 2] },
    });
    expect(handleRequest(engine, { id: 3, method: 'nope' })).toEqual({
      id: 3,
      error: { code: 'methodNotFound', message: 'unknown method "nope"' },
    });
  });
});
