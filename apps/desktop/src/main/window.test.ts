import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { BACKGROUND, createMainWindow, webPreferences } = await import('./window');

describe('main window', () => {
  beforeEach(() => {
    electron.resetElectron();
  });

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('uses secure web preferences', () => {
    expect(webPreferences(true)).toMatchObject({
      contextIsolation: true,
      sandbox: true,
      nodeIntegration: false,
      webSecurity: true,
      devTools: false,
    });
    expect(webPreferences(false).devTools).toBe(true);
  });

  it('loads the bundled UI and shows the window maximized when ready', () => {
    const window = createMainWindow(undefined, true) as unknown as electron.FakeBrowserWindow;
    expect(window.loadURL).toHaveBeenCalledWith('app://stackwerk/index.html');
    expect(window.options['backgroundColor']).toBe(BACKGROUND.light);
    window.emit('ready-to-show');
    expect(window.maximize).toHaveBeenCalled();
    expect(window.show).toHaveBeenCalled();
  });

  it('loads the dev server and keeps the default size for tests', () => {
    vi.stubEnv('STACKWERK_WINDOW_MAXIMIZE', '0');
    electron.nativeTheme.shouldUseDarkColors = true;
    const window = createMainWindow(
      'http://localhost:5173/',
      false,
    ) as unknown as electron.FakeBrowserWindow;
    expect(window.loadURL).toHaveBeenCalledWith('http://localhost:5173/');
    expect(window.options['backgroundColor']).toBe(BACKGROUND.dark);
    window.emit('ready-to-show');
    expect(window.maximize).not.toHaveBeenCalled();
    expect(window.show).toHaveBeenCalled();
  });

  it('sets the window icon except on macOS', () => {
    const platform = process.platform;
    for (const [os, hasIcon] of [
      ['darwin', false],
      ['win32', true],
    ] as const) {
      Object.defineProperty(process, 'platform', { value: os });
      const window = createMainWindow(undefined, true) as unknown as electron.FakeBrowserWindow;
      expect('icon' in window.options).toBe(hasIcon);
    }
    Object.defineProperty(process, 'platform', { value: platform });
  });
});
