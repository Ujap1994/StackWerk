import { dialog, type BrowserWindow } from 'electron';

import type { OpenKind, SaveExtension } from '@shared/api';

/** Extensions offered in the open dialog (RAW formats included). */
export const IMAGE_EXTENSIONS = [
  'tif',
  'tiff',
  'jpg',
  'jpeg',
  'png',
  'webp',
  'dng',
  'arw',
  'srf',
  'sr2',
  'cr2',
  'cr3',
  'crw',
  'nef',
  'nrw',
  'orf',
  'raf',
  'rw2',
  'rwl',
  'pef',
  'srw',
  'x3f',
  'iiq',
  '3fr',
  'erf',
  'mos',
  'mrw',
  'kdc',
  'dcr',
  'raw',
];

/** Asks for frames: image files (several) or one folder. */
export async function openFrames(window: BrowserWindow, kind: OpenKind): Promise<string[]> {
  const result =
    kind === 'folder'
      ? await dialog.showOpenDialog(window, { properties: ['openDirectory'] })
      : await dialog.showOpenDialog(window, {
          properties: ['openFile', 'multiSelections'],
          filters: [{ name: 'Images', extensions: IMAGE_EXTENSIONS }],
        });
  return result.canceled ? [] : result.filePaths;
}

/** Asks where to save a result; `null` if cancelled. */
export async function saveAs(
  window: BrowserWindow,
  defaultPath: string,
  extension: SaveExtension,
): Promise<string | null> {
  const result = await dialog.showSaveDialog(window, {
    defaultPath,
    filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
  });
  return result.canceled || result.filePath === '' ? null : result.filePath;
}
