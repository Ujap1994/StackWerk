/**
 * Generates the screenshots of the documentation and the README
 * (docs/public/screenshots). Run with `npm run docs:screenshots`.
 * Every picture comes from a fresh, isolated profile with neutral content.
 */
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

import { expect, test, type Page } from '@playwright/test';

import { createDemoStack, launchApp, removeTemp, stubDialogs, waitForEngine } from '../fixtures';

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

test('start screen with recent projects', async () => {
  const { page, close } = await launchApp({
    settings: {
      recentProjects: [
        '/Pictures/StackWerk Demo/Hoverfly.stackwerk',
        '/Pictures/StackWerk Demo/Moss.stackwerk',
        '/Pictures/StackWerk Demo/Quartz.stackwerk',
      ],
    },
  });
  await waitForEngine(page);
  await shoot(page, 'start-recent-projects');
  await close();
});

test('restoring a session after a crash', async () => {
  const profile = mkdtempSync(join(tmpdir(), 'stackwerk-docs-'));
  writeFileSync(
    join(profile, 'settings.json'),
    JSON.stringify({ language: 'en', disclaimerAcknowledged: true }),
  );
  writeFileSync(
    join(profile, 'recovery.stackwerk'),
    JSON.stringify({
      path: null,
      project: {
        format: 'stackwerk-project',
        version: 1,
        frames: Array.from({ length: 12 }, (_, i) => ({
          path: join(profile, `StackWerk Demo ${String(i + 1).padStart(2, '0')}.tif`),
          included: true,
        })),
        fusion: { preset: 'insects', method: 'pyramid' },
        selected: 0,
      },
    }),
  );
  const { page, close } = await launchApp({ userDataDir: profile });
  await page.getByTestId('recovery').waitFor();
  await shoot(page, 'project-recovery');
  await close();
  removeTemp(profile);
});

test('settings in German', async () => {
  const { page, close } = await launchApp({ settings: { language: 'de' } });
  await waitForEngine(page);
  await page.getByTestId('open-settings').click();
  await shoot(page, 'settings-language-de');
  await close();
});

test('stacking workflow with the demo stack', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-docs-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 8, 1600, 1000);
  const { app, page, close } = await launchApp();
  try {
    await waitForEngine(page);
    await stubDialogs(app, [demo]);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(8);
    await shoot(page, 'workspace-frames');
    await page.getByTestId('render').click();
    await expect(page.getByTestId('viewer-caption')).toContainText('Result', { timeout: 120_000 });
    await shoot(page, 'workspace-result');
    await page.getByTestId('export').click();
    await shoot(page, 'export-dialog');
    await page.getByTestId('export-dialog').getByText('Cancel').click();
    // Another method: the quick preview while the full resolution renders.
    await page.getByLabel(/Weighted/).check();
    await expect(page.getByTestId('preview-note')).toBeVisible();
    await shoot(page, 'workspace-preview');
    // The contribution map of the full result, pointing at a frame.
    await expect(page.getByTestId('preview-note')).toHaveCount(0, { timeout: 120_000 });
    await page.getByTestId('contributions').click();
    await expect(page.getByTestId('contribution-map')).toBeVisible({ timeout: 30_000 });
    const canvas = await page.getByTestId('viewer-canvas').boundingBox();
    await page.mouse.move(canvas!.x + canvas!.width * 0.4, canvas!.y + canvas!.height * 0.45);
    await expect(page.getByTestId('contribution-tip')).toBeVisible();
    await shoot(page, 'workspace-contributions');
    // The loupe and the clipping marks over the result, with its histogram.
    await page.getByTestId('contributions').click();
    await page.getByTestId('clipping').check();
    await expect(page.getByTestId('clipped')).toBeVisible({ timeout: 30_000 });
    await page.getByTestId('loupe-toggle').click();
    await page.mouse.move(canvas!.x + canvas!.width * 0.42, canvas!.y + canvas!.height * 0.5);
    await expect(page.getByTestId('loupe').locator('img')).toBeVisible({ timeout: 30_000 });
    await shoot(page, 'workspace-loupe');
    // The result next to a source frame, split, at 100 %.
    await page.getByTestId('loupe-toggle').click();
    await page.getByTestId('clipping').uncheck();
    await page.getByTestId('compare').selectOption('split');
    await expect(page.getByTestId('compare-image')).toBeVisible({ timeout: 30_000 });
    await page.getByTestId('actual-size').click();
    await expect(page.getByTestId('compare-tile')).toBeVisible({ timeout: 30_000 });
    await expect(page.getByTestId('viewer-tile')).toBeVisible({ timeout: 30_000 });
    await shoot(page, 'workspace-compare');
    // The command palette.
    await page.getByTestId('compare').selectOption('off');
    await page.keyboard.press('ControlOrMeta+K');
    await page.keyboard.type('zo');
    await shoot(page, 'command-palette');
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('palette')).not.toBeVisible();
    // The context menu of the image.
    const box = await page.getByTestId('viewer-canvas').boundingBox();
    await page.mouse.click(box!.x + box!.width * 0.3, box!.y + box!.height * 0.3, {
      button: 'right',
    });
    await expect(page.getByTestId('context-menu')).toBeVisible();
    await shoot(page, 'context-menu');
    await page.keyboard.press('Escape');
  } finally {
    await close();
    removeTemp(folder);
  }
});
