/**
 * The complete stacking flow in the real app with the synthetic demo stack:
 * import a folder, render, export; previews of another method; the
 * sharpness curve and the contribution map; resizing the panels; and
 * cancelling a render.
 */
import { existsSync, mkdtempSync, readFileSync } from 'node:fs';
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

test('shows sharpness, contributions and resizable panels', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-demo-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 6, 960, 640);
  const { app, page, close, userDataDir } = await launchApp();
  try {
    await waitForEngine(page);
    await stubDialogs(app, [demo]);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(6);
    // Every frame has a sharpness; the sharpest one is at 100 %.
    await expect(page.getByTestId('frame-meta').filter({ hasText: 'Sharpness 100 %' })).toHaveCount(
      1,
    );
    await expect(page.getByTestId('sharpness-curve')).toBeVisible();

    // Drag the frame list wider; the width is kept in the settings.
    const splitter = page.getByTestId('splitter-filmstrip');
    const box = await splitter.boundingBox();
    expect(box).not.toBeNull();
    const x = box!.x + box!.width / 2;
    const y = box!.y + box!.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + 80, y, { steps: 4 });
    await page.mouse.up();
    await expect(splitter).toHaveAttribute('aria-valuenow', '360');
    await expect
      .poll(() => {
        const stored = JSON.parse(readFileSync(join(userDataDir, 'settings.json'), 'utf8')) as {
          panels?: unknown;
        };
        return stored.panels;
      })
      .toEqual({ filmstrip: 360, inspector: 300 });
    await page.getByTestId('splitter-inspector').focus();
    await page.keyboard.press('ArrowLeft');
    await expect(page.getByTestId('splitter-inspector')).toHaveAttribute('aria-valuenow', '316');

    // The contribution map of the result from the real engine.
    await page.getByTestId('render').click();
    await expect(page.getByTestId('export')).toBeEnabled({ timeout: 120_000 });
    await page.getByTestId('contributions').click();
    await expect(page.getByTestId('contribution-map')).toBeVisible({ timeout: 30_000 });
    await expect(page.getByTestId('contribution-legend')).toContainText('Frame 6');
    await expect(page.getByTestId('frame-meta').filter({ hasText: 'share' })).toHaveCount(6);
    const canvas = await page.getByTestId('viewer-canvas').boundingBox();
    await page.mouse.move(canvas!.x + canvas!.width / 2, canvas!.y + canvas!.height / 2);
    await expect(page.getByTestId('contribution-tip')).toContainText('Frame');
    await expect(page.getByTestId('banner')).toHaveCount(0);
  } finally {
    await close();
    removeTemp(folder);
  }
});

test('inspects the result with histogram, clipping and loupe', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-demo-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 5, 960, 640);
  const { app, page, close } = await launchApp();
  try {
    await waitForEngine(page);
    await stubDialogs(app, [demo]);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(5);
    await page.getByTestId('render').click();
    await expect(page.getByTestId('export')).toBeEnabled({ timeout: 120_000 });
    // The histogram of the full result, measured by the engine.
    await expect(page.getByTestId('clipped')).toContainText('Highlights', { timeout: 30_000 });
    await expect(page.getByTestId('histogram').locator('path')).toHaveCount(4);
    await page.getByTestId('clipping').check();
    await expect(page.getByTestId('viewer-image')).toHaveAttribute('src', /^data:image\/jpeg/, {
      timeout: 30_000,
    });
    // The loupe shows actual pixels (PNG) under the pointer.
    await page.getByTestId('loupe-toggle').click();
    const canvas = await page.getByTestId('viewer-canvas').boundingBox();
    await page.mouse.move(canvas!.x + canvas!.width / 2, canvas!.y + canvas!.height / 2);
    await expect(page.getByTestId('loupe').locator('img')).toHaveAttribute(
      'src',
      /^data:image\/png/,
      { timeout: 30_000 },
    );
    // At 100 % and above the visible part is loaded without loss.
    await page.getByTestId('loupe-toggle').click();
    await page.getByTestId('actual-size').click();
    await expect(page.getByTestId('zoom')).toHaveText('100 %');
    await expect(page.getByTestId('viewer-tile')).toHaveAttribute('src', /^data:image\/png/, {
      timeout: 30_000,
    });
    await expect(page.getByTestId('banner')).toHaveCount(0);
  } finally {
    await close();
    removeTemp(folder);
  }
});

test('renders every method and flips between the results', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-demo-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 5, 960, 640);
  const { app, page, close } = await launchApp();
  try {
    await waitForEngine(page);
    const result = join(folder, 'pyramid.tif');
    await stubDialogs(app, [demo], result);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(5);
    await page.getByTestId('render-all').click();
    await expect(page.getByTestId('result-entry')).toHaveCount(3, { timeout: 180_000 });
    await expect(page.getByTestId('render-all')).toBeEnabled({ timeout: 60_000 });
    // The oldest result (Pyramid) comes back from disk for detail and export.
    const pyramid = page.getByTestId('result-entry').last();
    await expect(pyramid).toContainText('Pyramid');
    await pyramid.click();
    await expect(pyramid).toHaveAttribute('aria-pressed', 'true');
    await page.getByTestId('actual-size').click();
    await expect(page.getByTestId('viewer-tile')).toBeVisible({ timeout: 30_000 });
    await page.getByTestId('export').click();
    await page.getByTestId('export-choose').click();
    await expect(page.getByTestId('banner')).toContainText('Saved', { timeout: 60_000 });
    expect(existsSync(result)).toBe(true);
    // Removing a result.
    await page.getByLabel('Remove Depth Map').click();
    await expect(page.getByTestId('result-entry')).toHaveCount(2);
  } finally {
    await close();
    removeTemp(folder);
  }
});

test('compares the result with a source frame and another result', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-demo-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 5, 960, 640);
  const { app, page, close } = await launchApp();
  try {
    await waitForEngine(page);
    await stubDialogs(app, [demo]);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(5);
    await page.getByTestId('render').click();
    await expect(page.getByTestId('export')).toBeEnabled({ timeout: 120_000 });
    // The selected frame, aligned like the result, right of the split.
    await page.getByTestId('compare').selectOption('split');
    await expect(page.getByTestId('compare-image')).toBeVisible({ timeout: 30_000 });
    await page.getByTestId('actual-size').click();
    await expect(page.getByTestId('compare-tile')).toHaveAttribute('src', /^data:image\/png/, {
      timeout: 30_000,
    });
    await expect(page.getByTestId('viewer-tile')).toBeVisible({ timeout: 30_000 });
    // Another result side by side.
    await page.getByLabel(/Weighted/).check();
    await expect(page.getByTestId('result-entry')).toHaveCount(2, { timeout: 120_000 });
    await page.getByTestId('compare').selectOption('side');
    await page
      .getByTestId('compare-with')
      .selectOption({ label: 'Pyramid · Insects, hairy subjects' });
    await expect(page.getByTestId('compare-panes')).toBeVisible();
    await expect(page.getByTestId('compare-image')).toBeVisible();
    await expect(page.getByTestId('banner')).toHaveCount(0);
  } finally {
    await close();
    removeTemp(folder);
  }
});
