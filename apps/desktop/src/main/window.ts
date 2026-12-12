import { BrowserWindow, nativeTheme } from 'electron';

import { paths } from './paths';
import { APP_ORIGIN } from './urls';

/** Background colors matching the UI theme tokens (avoids a white flash). */
export const BACKGROUND = { light: '#f5f6f8', dark: '#111418' } as const;

/**
 * Shows the window maximized. `STACKWERK_WINDOW_MAXIMIZE=0` keeps the default
 * size, so end-to-end tests and screenshots look the same on every machine.
 */
export function present(window: BrowserWindow): void {
  if (process.env['STACKWERK_WINDOW_MAXIMIZE'] !== '0') {
    window.maximize();
  }
  window.show();
}

/** Secure web preferences for every window (see SECURITY.md). */
export function webPreferences(isPackaged: boolean): Electron.WebPreferences {
  return {
    preload: paths.preload,
    contextIsolation: true,
    sandbox: true,
    nodeIntegration: false,
    nodeIntegrationInWorker: false,
    nodeIntegrationInSubFrames: false,
    webSecurity: true,
    allowRunningInsecureContent: false,
    webviewTag: false,
    spellcheck: false,
    devTools: !isPackaged,
  };
}

export function createMainWindow(devUrl: string | undefined, isPackaged: boolean): BrowserWindow {
  const window = new BrowserWindow({
    width: 1280,
    height: 800,
    minWidth: 900,
    minHeight: 600,
    show: false,
    title: 'StackWerk',
    // macOS takes the icon from the app bundle; Windows and Linux need it here.
    ...(process.platform === 'darwin' ? {} : { icon: paths.windowIcon }),
    backgroundColor: nativeTheme.shouldUseDarkColors ? BACKGROUND.dark : BACKGROUND.light,
    webPreferences: webPreferences(isPackaged),
  });
  window.once('ready-to-show', () => {
    present(window);
  });
  void window.loadURL(devUrl ?? `${APP_ORIGIN}/index.html`);
  return window;
}
