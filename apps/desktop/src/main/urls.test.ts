import { join, resolve } from 'node:path';

import { describe, expect, it } from 'vitest';

import { APP_ORIGIN, isAllowedExternalUrl, originOf, resolveAppPath } from './urls';

describe('originOf', () => {
  it('handles custom schemes and http', () => {
    expect(originOf(`${APP_ORIGIN}/index.html`)).toBe('app://stackwerk');
    expect(originOf('http://localhost:5173/x')).toBe('http://localhost:5173');
  });

  it('returns null for invalid or host-less URLs', () => {
    expect(originOf('not a url')).toBeNull();
    expect(originOf('file:///etc/passwd')).toBeNull();
  });
});

describe('isAllowedExternalUrl', () => {
  it('allows project pages only', () => {
    expect(isAllowedExternalUrl('https://github.com/Ujap1994/StackWerk/issues')).toBe(true);
    expect(isAllowedExternalUrl('https://evil.example/')).toBe(false);
  });
});

describe('resolveAppPath', () => {
  const root = resolve('/srv/renderer');

  it('maps paths inside the root', () => {
    expect(resolveAppPath(root, '/')).toBe(join(root, 'index.html'));
    expect(resolveAppPath(root, '/assets/app.js')).toBe(join(root, 'assets', 'app.js'));
    expect(resolveAppPath(root, '/a%20b.css')).toBe(join(root, 'a b.css'));
  });

  it('rejects everything that leaves the root', () => {
    expect(resolveAppPath(root, '/../secret')).toBeNull();
    expect(resolveAppPath(root, '/%2e%2e/secret')).toBeNull();
    expect(resolveAppPath(root, '/a%00.js')).toBeNull();
    expect(resolveAppPath(root, '/%E0%A4%A')).toBeNull();
    expect(resolveAppPath(root, '/assets/..')).toBeNull();
  });
});
