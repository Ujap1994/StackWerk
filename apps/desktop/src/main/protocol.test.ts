import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { beforeEach, describe, expect, it, vi } from 'vitest';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { handleAppScheme, PRODUCTION_CSP, registerAppScheme } = await import('./protocol');

type Handler = (request: { url: string }) => Promise<Response>;

describe('app scheme', () => {
  beforeEach(() => {
    electron.resetElectron();
  });

  it('registers a secure, standard scheme', () => {
    registerAppScheme();
    expect(electron.protocol.registerSchemesAsPrivileged).toHaveBeenCalledWith([
      expect.objectContaining({
        scheme: 'app',
        privileges: expect.objectContaining({ standard: true, secure: true }) as unknown,
      }),
    ]);
  });

  it('serves files from the renderer folder with a strict policy', async () => {
    const root = mkdtempSync(join(tmpdir(), 'stackwerk-protocol-'));
    writeFileSync(join(root, 'index.html'), '<p>hi</p>');
    electron.net.fetch.mockImplementation(
      () => new Response('<p>hi</p>', { status: 200, headers: { 'Content-Type': 'text/html' } }),
    );
    handleAppScheme(root);
    const handler = electron.protocol.handle.mock.calls[0]?.[1] as Handler;

    const response = await handler({ url: 'app://stackwerk/' });
    expect(response.status).toBe(200);
    expect(await response.text()).toBe('<p>hi</p>');
    expect(response.headers.get('Content-Security-Policy')).toBe(PRODUCTION_CSP);
    expect(response.headers.get('X-Content-Type-Options')).toBe('nosniff');
    expect(electron.net.fetch.mock.calls[0]?.[0]).toMatch(/^file:.*index\.html$/u);
  });

  it('answers 404 for other hosts and paths outside the folder', async () => {
    handleAppScheme('/srv/renderer');
    const handler = electron.protocol.handle.mock.calls[0]?.[1] as Handler;
    expect((await handler({ url: 'app://elsewhere/index.html' })).status).toBe(404);
    expect((await handler({ url: 'app://stackwerk/..%2fsecret' })).status).toBe(404);
    expect(electron.net.fetch).not.toHaveBeenCalled();
  });

  it('allows nothing remote and no inline code', () => {
    expect(PRODUCTION_CSP).toContain("default-src 'none'");
    expect(PRODUCTION_CSP).toContain("script-src 'self'");
    expect(PRODUCTION_CSP).not.toContain('unsafe');
    expect(PRODUCTION_CSP).not.toContain('http');
  });
});
