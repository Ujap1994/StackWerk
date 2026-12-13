import { beforeEach, describe, expect, it, vi } from 'vitest';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { openFrames, saveAs } = await import('./files');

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
});
