/**
 * Generates the screenshots of the documentation and the README
 * (docs/public/screenshots). Run with `npm run docs:screenshots`.
 * Every picture comes from a fresh, isolated profile with neutral content.
 */
import { join, resolve } from 'node:path';

import { test, type Page } from '@playwright/test';

import { launchApp, waitForEngine } from '../fixtures';

const OUT = resolve(import.meta.dirname, '..', '..', '..', '..', 'docs', 'public', 'screenshots');

async function shoot(page: Page, name: string): Promise<void> {
  // Let images and fonts settle.
  await page.waitForTimeout(400);
  await page.screenshot({ path: join(OUT, `${name}.png`) });
}

for (const scheme of ['light', 'dark'] as const) {
  test(`main window (${scheme})`, async () => {
    const { app, page, close } = await launchApp({ colorScheme: scheme });
    await app.evaluate(({ nativeTheme }, value) => {
      nativeTheme.themeSource = value;
    }, scheme);
    await waitForEngine(page);
    await shoot(page, `main-window-${scheme}`);
    await close();
  });
}

test('first start notice', async () => {
  const { page, close } = await launchApp({ settings: null });
  await page.getByTestId('disclaimer').waitFor();
  await shoot(page, 'first-start-notice');
  await close();
});

test('about dialog', async () => {
  const { page, close } = await launchApp();
  await waitForEngine(page);
  await page.getByTestId('open-about').click();
  await shoot(page, 'about-dialog');
  await close();
});

test('settings in German', async () => {
  const { page, close } = await launchApp({ settings: { language: 'de' } });
  await waitForEngine(page);
  await page.getByTestId('open-settings').click();
  await shoot(page, 'settings-language-de');
  await close();
});
