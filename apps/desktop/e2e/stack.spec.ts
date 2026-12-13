/**
 * The complete stacking flow in the real app with the synthetic demo stack:
 * import a folder, render, export; previews of another method; and
 * cancelling a render.
 */
import { existsSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { expect, test } from '@playwright/test';

import { createDemoStack, launchApp, removeTemp, stubDialogs, waitForEngine } from './fixtures';

test('imports, stacks and exports the demo stack', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-demo-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 5);
  const { app, page, close } = await launchApp();
  try {
    await waitForEngine(page);
    const result = join(folder, 'result.tif');
    await stubDialogs(app, [demo], result);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(5);
    await expect(page.getByTestId('frame-count')).toHaveText('5 of 5 included');
    await page.getByTestId('preset').selectOption('minerals');
    await page.getByTestId('render').click();
    await expect(page.getByTestId('viewer-caption')).toContainText('Result', { timeout: 120_000 });
    await page.getByTestId('actual-size').click();
    await expect(page.getByTestId('viewer-tile')).toBeVisible({ timeout: 30_000 });
    await page.getByTestId('export').click();
    await page.getByTestId('export-choose').click();
    await expect(page.getByTestId('banner')).toContainText('Saved', { timeout: 60_000 });
    expect(existsSync(result)).toBe(true);
  } finally {
    await close();
    removeTemp(folder);
  }
});

test('previews another method at once and then renders it in full', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-demo-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 8, 1200, 800);
  const { app, page, close } = await launchApp();
  try {
    await waitForEngine(page);
    await stubDialogs(app, [demo]);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(8);
    await page.getByTestId('render').click();
    await expect(page.getByTestId('export')).toBeEnabled({ timeout: 120_000 });
    await page.getByLabel(/Weighted/).check();
    await expect(page.getByTestId('preview-note')).toBeVisible();
    await expect(page.getByTestId('export')).toBeDisabled();
    await expect(page.getByTestId('preview-note')).toHaveCount(0, { timeout: 120_000 });
    await expect(page.getByTestId('export')).toBeEnabled();
    await expect(page.getByTestId('banner')).toHaveCount(0);
  } finally {
    await close();
    removeTemp(folder);
  }
});

test('a running render can be cancelled', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-demo-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 8, 1200, 800);
  const { app, page, close } = await launchApp();
  try {
    await waitForEngine(page);
    await stubDialogs(app, [demo]);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(8);
    await page.getByTestId('render').click();
    await page.getByTestId('cancel').click();
    await expect(page.getByTestId('render')).toBeEnabled({ timeout: 60_000 });
    await expect(page.getByTestId('banner')).toHaveCount(0);
  } finally {
    await close();
    removeTemp(folder);
  }
});
