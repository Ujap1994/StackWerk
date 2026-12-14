/**
 * Commands in the real app: the command palette and keyboard shortcuts
 * (including one changed in the settings), a context menu and a tooltip.
 */
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { expect, test } from '@playwright/test';

import { createDemoStack, launchApp, removeTemp, stubDialogs, waitForEngine } from './fixtures';

test('runs commands from the palette and the keyboard', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-demo-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 4);
  const { app, page, close } = await launchApp();
  try {
    await waitForEngine(page);
    await stubDialogs(app, [demo]);
    await page.getByTestId('open-folder').click();
    await expect(page.getByTestId('frame')).toHaveCount(4);
    // The palette: type a few letters, Enter runs the command.
    await page.keyboard.press('ControlOrMeta+K');
    await expect(page.getByTestId('palette')).toBeVisible();
    await page.keyboard.type('rendr');
    await expect(page.getByTestId('palette-item').first()).toContainText('Render');
    await page.keyboard.press('Enter');
    await expect(page.getByTestId('export')).toBeEnabled({ timeout: 120_000 });
    // Single keys: frames, loupe, compare.
    await page.keyboard.press('.');
    await expect(page.getByTitle('StackWerk Demo 02.tif')).toHaveAttribute('aria-current', 'true');
    await page.keyboard.press('l');
    await expect(page.getByTestId('loupe-toggle')).toHaveAttribute('aria-pressed', 'true');
    await page.keyboard.press('v');
    await expect(page.getByTestId('compare')).toHaveValue('split');
    // A changed shortcut works at once.
    await page.getByTestId('open-settings').click();
    await page.getByTestId('shortcut-compare').click();
    await page.keyboard.press('g');
    await expect(page.getByTestId('shortcut-compare')).toHaveText('G');
    await page.getByTestId('settings-close').click();
    await page.keyboard.press('g');
    await expect(page.getByTestId('compare')).toHaveValue('side');
    await page.keyboard.press('v');
    await expect(page.getByTestId('compare')).toHaveValue('side');
    // A context menu on a frame, and a tooltip with its shortcut.
    await page.getByTitle('StackWerk Demo 03.tif').click({ button: 'right' });
    await page.getByTestId('context-menu').getByText('Leave out of the stack').click();
    await expect(page.getByTestId('frame-count')).toHaveText('3 of 4 included');
    await page.getByTestId('actual-size').hover();
    await expect(page.getByTestId('tooltip')).toContainText('One pixel of the result');
    await expect(page.getByTestId('tooltip')).toContainText('1');
  } finally {
    await close();
    removeTemp(folder);
  }
});
