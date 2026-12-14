import { beforeEach, describe, expect, it, vi } from 'vitest';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { confirmDiscard, openFrames, openProjectDialog, saveAs, saveProjectDialog } =
  await import('./files');
const { createTranslator } = await import('@shared/i18n');
const t = createTranslator('en');

const window = {} as never;

describe('file dialogs', () => {
  beforeEach(() => {
    electron.resetElectron();
  });

  it('opens files or a folder', async () => {
    electron.dialog.showOpenDialog.mockResolvedValueOnce({
      canceled: false,
      filePaths: ['/a.tif'],
    });
    await expect(openFrames(window, 'files')).resolves.toEqual(['/a.tif']);
    expect(electron.dialog.showOpenDialog).toHaveBeenLastCalledWith(
      window,
      expect.objectContaining({ properties: ['openFile', 'multiSelections'] }),
    );
    electron.dialog.showOpenDialog.mockResolvedValueOnce({ canceled: true, filePaths: [] });
    await expect(openFrames(window, 'folder')).resolves.toEqual([]);
    expect(electron.dialog.showOpenDialog).toHaveBeenLastCalledWith(window, {
      properties: ['openDirectory'],
    });
  });

  it('asks where to save', async () => {
    electron.dialog.showSaveDialog.mockResolvedValueOnce({ canceled: false, filePath: '/r.tif' });
    await expect(saveAs(window, '/x/r.tif', 'tif')).resolves.toBe('/r.tif');
    electron.dialog.showSaveDialog.mockResolvedValueOnce({ canceled: true, filePath: '' });
    await expect(saveAs(window, '/x/r.tif', 'png')).resolves.toBeNull();
    electron.dialog.showSaveDialog.mockResolvedValueOnce({ canceled: false, filePath: '' });
    await expect(saveAs(window, '/x/r.tif', 'jpg')).resolves.toBeNull();
  });

  it('opens and saves projects', async () => {
    await expect(openProjectDialog(window, t)).resolves.toBeNull();
    electron.dialog.showOpenDialog.mockResolvedValueOnce({ canceled: false, filePaths: [] });
    await expect(openProjectDialog(window, t)).resolves.toBeNull();
    electron.dialog.showOpenDialog.mockResolvedValueOnce({
      canceled: false,
      filePaths: ['/p/Bee.stackwerk'],
    });
    await expect(openProjectDialog(window, t)).resolves.toBe('/p/Bee.stackwerk');
    expect(electron.dialog.showOpenDialog).toHaveBeenLastCalledWith(window, {
      properties: ['openFile'],
      filters: [{ name: 'StackWerk Project', extensions: ['stackwerk'] }],
    });
    await expect(saveProjectDialog(window, t)).resolves.toBeNull();
    electron.dialog.showSaveDialog.mockResolvedValueOnce({ canceled: false, filePath: '' });
    await expect(saveProjectDialog(window, t)).resolves.toBeNull();
    electron.dialog.showSaveDialog.mockResolvedValueOnce({
      canceled: false,
      filePath: '/p/x.stackwerk',
    });
    await expect(saveProjectDialog(window, t)).resolves.toBe('/p/x.stackwerk');
    expect(electron.dialog.showSaveDialog).toHaveBeenLastCalledWith(
      window,
      expect.objectContaining({ defaultPath: 'Untitled.stackwerk' }),
    );
  });

  it('asks whether to save changes', async () => {
    for (const [response, choice] of [
      [0, 'save'],
      [1, 'discard'],
      [2, 'cancel'],
      [7, 'cancel'],
    ] as const) {
      electron.dialog.showMessageBox.mockResolvedValueOnce({ response });
      await expect(confirmDiscard(window, t, 'Bee')).resolves.toBe(choice);
    }
  });
});
