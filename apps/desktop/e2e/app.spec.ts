import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

import { expect, test, type Page } from '@playwright/test';

import type { StackWerkApi } from '../src/shared/api';

import {
  APP_DIR,
  APP_VERSION,
  clickMenu,
  launchApp,
  menuLabels,
  removeTemp,
  testEnv,
  waitForEngine,
} from './fixtures';

const isMac = process.platform === 'darwin';

/** Path of the Electron binary (the `electron` package exports it). */
const electronPath = createRequire(import.meta.url)('electron') as string;

/** The preload API as the page sees it. */
interface ApiWindow {
  readonly stackwerk: StackWerkApi;
}

function engineGeneration(page: Page): Promise<number> {
  return page.evaluate(() =>
    (window as unknown as ApiWindow).stackwerk.engine.status().then((status) => status.generation),
  );
}

test('first start shows the pre-release notice once', async () => {
  const first = await launchApp({ settings: null });
  const notice = first.page.getByTestId('disclaimer');
  await expect(notice).toBeVisible();
  await expect(notice).toContainText('has not reached version 1.0.0');
  // It must be acknowledged: Escape does not close it.
  await first.page.keyboard.press('Escape');
  await expect(notice).toBeVisible();
  await first.page.getByTestId('disclaimer-accept').click();
  await expect(notice).toBeHidden();
  const settings = JSON.parse(readFileSync(join(first.userDataDir, 'settings.json'), 'utf8')) as {
    disclaimerAcknowledged: boolean;
  };
  expect(settings.disclaimerAcknowledged).toBe(true);
  await first.app.close();

  const second = await launchApp({ userDataDir: first.userDataDir });
  await waitForEngine(second.page);
  await expect(second.page.getByTestId('disclaimer')).toBeHidden();
  await second.close();
  removeTemp(first.userDataDir);
});

test('the UI talks to the Rust engine in its own process', async () => {
  const { page, close } = await launchApp();
  const errors: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error') {
      errors.push(message.text());
    }
  });
  await waitForEngine(page);
  await expect(page.getByTestId('engine-version')).toHaveText(APP_VERSION);
  await expect(page.getByTestId('engine-round-trip')).toHaveText(/^\d+(\.\d)? ms$/u);
  await page.getByTestId('engine-ping').click();
  await expect(page.getByTestId('engine-round-trip')).toHaveText(/ms$/u);
  await expect(page.getByTestId('status-version')).toHaveText(`v${APP_VERSION}`);
  expect(errors).toEqual([]);
  await close();
});

test('switches between English and German without a restart', async () => {
  const { app, page, userDataDir, close } = await launchApp();
  await waitForEngine(page);
  await expect(page.getByRole('heading', { name: 'Welcome to StackWerk' })).toBeVisible();

  await page.getByTestId('open-settings').click();
  await page.locator('label', { has: page.getByTestId('language-de') }).click();
  await expect(page.getByRole('heading', { name: 'Willkommen bei StackWerk' })).toBeVisible();
  await expect(page.getByTestId('status-language')).toHaveText('Deutsch');
  await expect.poll(() => menuLabels(app)).toContain('Hilfe');
  const stored = JSON.parse(readFileSync(join(userDataDir, 'settings.json'), 'utf8')) as {
    language: string;
  };
  expect(stored.language).toBe('de');
  await page.getByTestId('settings-close').click();

  // The native menu switches back.
  await clickMenu(app, ['Darstellung', 'Sprache', 'English']);
  await expect(page.getByRole('heading', { name: 'Welcome to StackWerk' })).toBeVisible();
  await expect.poll(() => menuLabels(app)).toContain('Help');
  await close();
});

test('follows the system language by default', async () => {
  const { app, page, close } = await launchApp({
    settings: { language: 'system' },
    systemLanguages: 'de-DE,en-US',
  });
  await expect(page.getByRole('heading', { name: 'Willkommen bei StackWerk' })).toBeVisible();
  expect(await menuLabels(app)).toContain('Hilfe');
  await page.getByTestId('open-settings').click();
  await expect(page.getByText('Systemstandard (Deutsch)')).toBeVisible();
  await close();
});

test('About shows versions, the engine and the disclaimer', async () => {
  const { app, page, close } = await launchApp();
  await waitForEngine(page);
  await page.getByTestId('open-about').click();
  const about = page.getByTestId('about');
  await expect(about).toBeVisible();
  await expect(page.getByTestId('about-version')).toHaveText(`Version ${APP_VERSION}`);
  await expect(page.getByTestId('about-engine')).toContainText(APP_VERSION);
  await expect(page.getByTestId('about-disclaimer')).toContainText('Pre-release software.');
  await page.getByTestId('about-close').click();
  await expect(about).toBeHidden();

  await clickMenu(app, isMac ? ['StackWerk', 'About StackWerk'] : ['Help', 'About StackWerk']);
  await expect(about).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(about).toBeHidden();

  await clickMenu(app, ['Help', 'Pre-release Notice']);
  await expect(page.getByTestId('disclaimer')).toBeVisible();
  await page.getByTestId('disclaimer-accept').click();
  await expect(page.getByTestId('disclaimer')).toBeHidden();
  await close();
});

test('closing the window quits the app', async () => {
  const { app, page, userDataDir } = await launchApp();
  await waitForEngine(page);
  const exited = new Promise<number | null>((resolve) => {
    app.process().once('exit', (code) => {
      resolve(code);
    });
  });
  await app.evaluate(({ BrowserWindow }) => {
    BrowserWindow.getAllWindows()[0]?.close();
  });
  expect(await exited).toBe(0);
  removeTemp(userDataDir);
});

test('only one instance runs at a time', async () => {
  const { app, page, userDataDir, close } = await launchApp();
  await waitForEngine(page);
  const args = [APP_DIR, ...(process.platform === 'linux' ? ['--no-sandbox'] : [])];
  const second = spawn(electronPath, args, {
    env: testEnv(userDataDir),
    stdio: 'ignore',
  });
  const code = await new Promise<number | null>((resolve) => {
    second.once('exit', resolve);
  });
  expect(code).toBe(0);
  expect(await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows().length)).toBe(1);
  await close();
});

test('the renderer is sandboxed, isolated and locked down', async () => {
  const { app, page, close } = await launchApp();
  await waitForEngine(page);
  const globals = await page.evaluate(() => {
    const scope = window as unknown as Record<string, unknown>;
    return {
      require: typeof scope['require'],
      process: typeof scope['process'],
      api: Object.keys((window as unknown as ApiWindow).stackwerk).sort(),
    };
  });
  expect(globals).toEqual({
    require: 'undefined',
    process: 'undefined',
    api: ['app', 'engine', 'files', 'log', 'project', 'settings'],
  });

  const preferences = await app.evaluate(({ BrowserWindow }) => {
    // Not in Electron's type declarations, but available at runtime.
    const contents = BrowserWindow.getAllWindows()[0]?.webContents as unknown as {
      getLastWebPreferences: () => Electron.WebPreferences | null;
    };
    const prefs = contents.getLastWebPreferences();
    return {
      contextIsolation: prefs?.contextIsolation,
      sandbox: prefs?.sandbox,
      nodeIntegration: prefs?.nodeIntegration,
    };
  });
  expect(preferences).toEqual({ contextIsolation: true, sandbox: true, nodeIntegration: false });

  // The Content Security Policy blocks inline scripts.
  const injected = await page.evaluate(() => {
    const script = document.createElement('script');
    script.textContent = 'window.__injected = true;';
    document.head.append(script);
    return (window as unknown as Record<string, unknown>)['__injected'] ?? false;
  });
  expect(injected).toBe(false);
  expect(page.url()).toBe('app://stackwerk/index.html');
  await close();
});

test('the engine restarts after a crash and the UI reconnects', async () => {
  const { page, close } = await launchApp();
  await waitForEngine(page);
  await page.evaluate(() => {
    (window as unknown as ApiWindow).stackwerk.engine.crashForTest();
  });
  await expect.poll(() => engineGeneration(page)).toBe(2);
  await waitForEngine(page);
  await expect(page.getByTestId('engine-version')).toHaveText(APP_VERSION);
  await close();
});
