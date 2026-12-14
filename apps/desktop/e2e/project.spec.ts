/**
 * Projects in the real app: saving a session as a `.stackwerk` file,
 * opening it again from the start screen after a restart, and restoring an
 * unsaved session after a crash.
 */
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { expect, test } from '@playwright/test';

import {
  clickMenu,
  createDemoStack,
  launchApp,
  removeTemp,
  stubDialogs,
  waitForEngine,
} from './fixtures';

test('saves a project and opens it again after a restart', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-project-'));
  const demo = join(folder, 'StackWerk Demo');
  await createDemoStack(demo, 4);
  const file = join(folder, 'Demo.stackwerk');
  const profile = mkdtempSync(join(tmpdir(), 'stackwerk-e2e-'));
  writeFileSync(
    join(profile, 'settings.json'),
    JSON.stringify({ language: 'en', disclaimerAcknowledged: true }),
  );
  try {
    const first = await launchApp({ userDataDir: profile });
    await waitForEngine(first.page);
    await stubDialogs(first.app, [demo], file);
    await first.page.getByTestId('open-folder').click();
    await expect(first.page.getByTestId('frame')).toHaveCount(4);
    await first.page.getByLabel('Include StackWerk Demo 02.tif').uncheck();
    await first.page.getByLabel(/Depth Map/).check();
    await expect
      .poll(() =>
        first.app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.getTitle()),
      )
      .toBe('• StackWerk');
    await clickMenu(first.app, ['File', 'Save Project']);
    await expect(first.page.getByTestId('banner')).toContainText('Saved project');
    await expect
      .poll(() =>
        first.app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.getTitle()),
      )
      .toBe('Demo — StackWerk');
    const saved = JSON.parse(readFileSync(file, 'utf8')) as {
      frames: { path: string; included: boolean }[];
    };
    expect(saved.frames[0]?.path).toBe('StackWerk Demo/StackWerk Demo 01.tif');
    expect(saved.frames[1]?.included).toBe(false);
    await first.close();

    // After a restart the project is on the start screen.
    const second = await launchApp({ userDataDir: profile });
    await waitForEngine(second.page);
    await second.page.getByTestId('recent-projects').getByText('Demo').click();
    await expect(second.page.getByTestId('frame')).toHaveCount(4);
    await expect(second.page.getByTestId('frame-count')).toHaveText('3 of 4 included');
    await expect(second.page.getByLabel(/Depth Map/)).toBeChecked();
    await second.close();
  } finally {
    removeTemp(profile);
    removeTemp(folder);
  }
});

test('restores unsaved work after a crash', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'stackwerk-project-'));
  const demo = join(folder, 'StackWerk Demo');
  const paths = await createDemoStack(demo, 3);
  const profile = mkdtempSync(join(tmpdir(), 'stackwerk-e2e-'));
  writeFileSync(
    join(profile, 'settings.json'),
    JSON.stringify({ language: 'en', disclaimerAcknowledged: true }),
  );
  // What a session that ended without closing leaves behind.
  writeFileSync(
    join(profile, 'recovery.stackwerk'),
    JSON.stringify({
      path: null,
      project: {
        format: 'stackwerk-project',
        version: 1,
        frames: paths.map((path) => ({ path, included: true })),
        fusion: { preset: 'minerals', method: 'depthmap' },
        selected: 2,
      },
    }),
  );
  try {
    const { page, close } = await launchApp({ userDataDir: profile });
    await waitForEngine(page);
    await expect(page.getByTestId('recovery')).toBeVisible();
    await expect(page.getByTestId('recovery')).toContainText('3 frames');
    await page.getByTestId('recovery-restore').click();
    await expect(page.getByTestId('frame')).toHaveCount(3);
    await expect(page.getByTestId('viewer-caption')).toContainText('Frame 3');
    await expect(page.getByTestId('preset')).toHaveValue('minerals');
    await close();
  } finally {
    removeTemp(profile);
    removeTemp(folder);
  }
});
