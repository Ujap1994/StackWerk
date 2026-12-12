import { join } from 'node:path';

import { app } from 'electron';

/** Directory of the bundled main-process files (`out/main`). */
const mainDir = import.meta.dirname;

/** Absolute paths to the app's runtime files. */
export const paths = {
  preload: join(mainDir, '../preload/index.cjs'),
  engineHost: join(mainDir, 'engine-host.js'),
  renderer: join(mainDir, '../renderer'),
  /** Window icon (Windows and Linux); macOS takes it from the app bundle. */
  windowIcon: join(mainDir, '../renderer/favicon.png'),
  /** Dock icon for development runs (packaged macOS apps use the .icns). */
  devDockIcon: join(mainDir, '../../build/icon-macos.png'),
  /** Directory that holds the native engine (`stackwerk_node.<platform>-<arch>.node`). */
  nativeDir(): string {
    // Development: apps/desktop/native, two levels above out/main.
    return app.isPackaged ? join(process.resourcesPath, 'native') : join(mainDir, '../../native');
  },
} as const;

function env(name: string): string | undefined {
  const value = process.env[name];
  return value === undefined || value === '' ? undefined : value;
}

/** Dev server URL injected by electron-vite in development, otherwise `undefined`. */
export function devServerUrl(): string | undefined {
  return app.isPackaged ? undefined : env('ELECTRON_RENDERER_URL');
}

/** `true` when automated tests enabled the test hooks. */
export function testHooksEnabled(): boolean {
  return env('STACKWERK_TEST_HOOKS') === '1';
}

/** Profile folder override for tests and screenshot automation. */
export function userDataOverride(): string | undefined {
  return env('STACKWERK_USER_DATA_DIR');
}

/** Test hook: pretends the operating system prefers these languages. */
export function systemLanguagesOverride(): string[] | undefined {
  const value = env('STACKWERK_SYSTEM_LANGUAGES');
  return testHooksEnabled() && value !== undefined ? value.split(',') : undefined;
}
