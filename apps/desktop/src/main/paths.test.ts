import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { devServerUrl, paths, systemLanguagesOverride, testHooksEnabled, userDataOverride } =
  await import('./paths');

describe('paths', () => {
  beforeEach(() => {
    electron.resetElectron();
  });

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('finds the native engine next to the app in development', () => {
    expect(paths.nativeDir()).toBe(join(import.meta.dirname, '../../native'));
  });

  it('finds the native engine in the resources of a packaged app', () => {
    electron.app.isPackaged = true;
    const resources = join('/opt', 'StackWerk', 'resources');
    vi.stubGlobal('process', { ...process, resourcesPath: resources });
    expect(paths.nativeDir()).toBe(join(resources, 'native'));
    vi.unstubAllGlobals();
  });

  it('uses the dev server only in development', () => {
    vi.stubEnv('ELECTRON_RENDERER_URL', 'http://localhost:5173');
    expect(devServerUrl()).toBe('http://localhost:5173');
    electron.app.isPackaged = true;
    expect(devServerUrl()).toBeUndefined();
    electron.app.isPackaged = false;
    vi.stubEnv('ELECTRON_RENDERER_URL', '');
    expect(devServerUrl()).toBeUndefined();
  });

  it('reads the test hooks', () => {
    vi.stubEnv('STACKWERK_TEST_HOOKS', '');
    vi.stubEnv('STACKWERK_SYSTEM_LANGUAGES', 'de-DE,en');
    expect(testHooksEnabled()).toBe(false);
    expect(systemLanguagesOverride()).toBeUndefined();
    vi.stubEnv('STACKWERK_TEST_HOOKS', '1');
    expect(testHooksEnabled()).toBe(true);
    expect(systemLanguagesOverride()).toEqual(['de-DE', 'en']);
    vi.stubEnv('STACKWERK_SYSTEM_LANGUAGES', '');
    expect(systemLanguagesOverride()).toBeUndefined();
  });

  it('reads the profile override', () => {
    vi.stubEnv('STACKWERK_USER_DATA_DIR', '/tmp/profile');
    expect(userDataOverride()).toBe('/tmp/profile');
    vi.stubEnv('STACKWERK_USER_DATA_DIR', '');
    expect(userDataOverride()).toBeUndefined();
  });
});
