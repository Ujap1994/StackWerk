import { dialog, type BrowserWindow } from 'electron';

import type { DiscardChoice, OpenKind, SaveExtension } from '@shared/api';
import type { Translate } from '@shared/i18n';
import { PROJECT_EXTENSION } from '@shared/project';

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

/** Asks for a project file to open; `null` if cancelled. */
export async function openProjectDialog(
  window: BrowserWindow,
  t: Translate,
): Promise<string | null> {
  const result = await dialog.showOpenDialog(window, {
    properties: ['openFile'],
    filters: [{ name: t('project.fileType'), extensions: [PROJECT_EXTENSION] }],
  });
  return result.canceled ? null : (result.filePaths[0] ?? null);
}

/** Asks where to save a project; `null` if cancelled. */
export async function saveProjectDialog(
  window: BrowserWindow,
  t: Translate,
): Promise<string | null> {
  const result = await dialog.showSaveDialog(window, {
    defaultPath: `${t('project.untitled')}.${PROJECT_EXTENSION}`,
    filters: [{ name: t('project.fileType'), extensions: [PROJECT_EXTENSION] }],
  });
  return result.canceled || result.filePath === '' ? null : result.filePath;
}

/** Asks whether to save the changes of project `name` (a new one for `null`) first. */
export async function confirmDiscard(
  window: BrowserWindow,
  t: Translate,
  name: string | null,
): Promise<DiscardChoice> {
  const choices: DiscardChoice[] = ['save', 'discard', 'cancel'];
  const { response } = await dialog.showMessageBox(window, {
    type: 'warning',
    message: name === null ? t('project.saveNew') : t('project.saveChanges', { name }),
    detail: t('project.lost'),
    buttons: [t('project.save'), t('project.dontSave'), t('project.cancel')],
    defaultId: 0,
    cancelId: 2,
  });
  return choices[response] ?? 'cancel';
}
