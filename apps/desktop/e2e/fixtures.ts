import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

import { _electron as electron, type ElectronApplication, type Page } from '@playwright/test';

export const APP_DIR = resolve(import.meta.dirname, '..');

/** The version of the app under test (from its package.json). */
export const APP_VERSION = (
  JSON.parse(readFileSync(join(APP_DIR, 'package.json'), 'utf8')) as { version: string }
).version;

export interface LaunchOptions {
  /** Reuse an existing profile directory instead of a fresh one. */
  readonly userDataDir?: string;
  /**
   * Settings written to a fresh profile before start. Default: English UI
   * with the pre-release notice already acknowledged. `null` starts with an
   * empty profile (a real first start).
   */
  readonly settings?: Record<string, unknown> | null;
  /** Languages the "operating system" prefers (test hook). */
  readonly systemLanguages?: string;
  /** More environment variables for the app. */
  readonly env?: Readonly<Record<string, string>>;
  /** Forces the light or dark theme (screenshots); default: the system's. */
  readonly colorScheme?: 'light' | 'dark';
}

export interface LaunchedApp {
  readonly app: ElectronApplication;
  readonly page: Page;
  readonly userDataDir: string;
  close: () => Promise<void>;
}

/** Environment for a test run of the app with an isolated profile. */
export function testEnv(userDataDir: string, options: LaunchOptions = {}): Record<string, string> {
  const env: Record<string, string> = {};
  for (const [key, value] of Object.entries(process.env)) {
    if (value !== undefined) {
      env[key] = value;
    }
  }
  return {
    ...env,
    STACKWERK_USER_DATA_DIR: userDataDir,
    STACKWERK_TEST_HOOKS: '1',
    // The same window size on every machine (the app starts maximized).
    STACKWERK_WINDOW_MAXIMIZE: '0',
    STACKWERK_SYSTEM_LANGUAGES: options.systemLanguages ?? 'en-US',
    ...options.env,
    ELECTRON_RENDERER_URL: '',
  };
}

/** Starts the built app with an isolated profile and the test hooks enabled. */
export async function launchApp(options: LaunchOptions = {}): Promise<LaunchedApp> {
  const userDataDir = options.userDataDir ?? mkdtempSync(join(tmpdir(), 'stackwerk-e2e-'));
  if (options.userDataDir === undefined && options.settings !== null) {
    writeFileSync(
      join(userDataDir, 'settings.json'),
      JSON.stringify({ language: 'en', disclaimerAcknowledged: true, ...options.settings }),
    );
  }
  const app = await electron.launch({
    // Start the app folder (not the script) so the version comes from package.json.
    args: [APP_DIR],
    cwd: APP_DIR,
    colorScheme: options.colorScheme ?? null,
    // The OS sandbox needs extra privileges on Linux CI runners.
    chromiumSandbox: process.platform !== 'linux',
    env: testEnv(userDataDir, options),
  });
  const page = await app.firstWindow();
  await page.waitForLoadState('domcontentloaded');
  return {
    app,
    page,
    userDataDir,
    close: async () => {
      await app.close().catch(() => undefined);
      if (options.userDataDir === undefined) {
        removeTemp(userDataDir);
      }
    },
  };
}

/** Waits until the UI shows a working engine round trip. */
export async function waitForEngine(page: Page): Promise<void> {
  await page.getByTestId('engine-status').and(page.locator('[data-state="ready"]')).waitFor();
}

/** Clicks a native menu item by its path of labels (for example ['Help', 'Pre-release Notice']). */
export async function clickMenu(app: ElectronApplication, path: readonly string[]): Promise<void> {
  await app.evaluate(({ Menu }, labels) => {
    let items = Menu.getApplicationMenu()?.items ?? [];
    let found: Electron.MenuItem | undefined;
    for (const label of labels) {
      found = items.find((item) => item.label === label);
      if (found === undefined) {
        throw new Error(`menu item "${label}" not found`);
      }
      items = found.submenu?.items ?? [];
    }
    found?.click();
  }, path);
}

/** Labels of the top-level native menu. */
export async function menuLabels(app: ElectronApplication): Promise<string[]> {
  return app.evaluate(
    ({ Menu }) => Menu.getApplicationMenu()?.items.map((item) => item.label) ?? [],
  );
}

/**
 * Deletes a temporary folder. On Windows, Electron's helper processes may
 * keep files open for a moment after the app quits, so this retries and
 * never fails a test (the OS cleans up its temp folder).
 */
export function removeTemp(path: string): void {
  try {
    rmSync(path, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  } catch {
    // Left for the operating system to clean up.
  }
}
