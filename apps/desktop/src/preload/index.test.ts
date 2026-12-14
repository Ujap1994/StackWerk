import { beforeEach, describe, expect, it, vi } from 'vitest';

import { ENGINE_PORT_MESSAGE, IPC } from '@shared/api';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

type Handler = (event: unknown, payload?: unknown) => void;

const postMessage = vi.fn();
vi.stubGlobal('window', { postMessage });

// The preload registers its listeners once, when it is loaded.
const { api } = await import('./index');
const exposed = electron.contextBridge.exposeInMainWorld.mock.calls[0];
const portHandler = electron.ipcRenderer.on.mock.calls.find(
  ([channel]) => channel === IPC.enginePort,
)?.[1] as Handler;

describe('preload', () => {
  beforeEach(() => {
    for (const fake of Object.values(electron.ipcRenderer)) {
      fake.mockClear();
    }
    postMessage.mockClear();
  });

  function handlerFor(channel: string): Handler {
    const call = electron.ipcRenderer.on.mock.calls.find(([name]) => name === channel);
    return call?.[1] as Handler;
  }

  it('exposes the API as window.stackwerk', () => {
    expect(exposed).toEqual(['stackwerk', api]);
  });

  it('invokes and sends on the right channels', async () => {
    await api.app.info();
    await api.settings.get();
    await api.settings.set({ language: 'de' });
    await api.engine.status();
    await api.files.open('folder');
    await api.files.saveAs('/x/result.tif', 'tif');
    const project = {
      frames: [],
      fusion: { preset: null, method: 'pyramid' as const },
      selected: 0,
    };
    await api.project.open('/p/Bee.stackwerk');
    await api.project.save(project, null);
    await api.project.confirmDiscard('Bee');
    await api.project.recovery();
    expect(electron.ipcRenderer.invoke.mock.calls).toEqual([
      [IPC.appInfo],
      [IPC.settingsGet],
      [IPC.settingsSet, { language: 'de' }],
      [IPC.engineStatus],
      [IPC.filesOpen, 'folder'],
      [IPC.filesSaveAs, '/x/result.tif', 'tif'],
      [IPC.projectOpen, '/p/Bee.stackwerk'],
      [IPC.projectSave, project, null],
      [IPC.projectConfirm, 'Bee'],
      [IPC.projectRecovery],
    ]);
    api.app.openExternal('https://github.com/Ujap1994/StackWerk');
    api.engine.requestPort();
    api.engine.crashForTest();
    api.log('warn', 'careful');
    api.project.autosave(null);
    api.project.setState({ name: null, dirty: false });
    api.project.close();
    expect(electron.ipcRenderer.send.mock.calls).toEqual([
      [IPC.openExternal, 'https://github.com/Ujap1994/StackWerk'],
      [IPC.engineRequestPort],
      [IPC.testCrashEngine],
      [IPC.logWrite, 'warn', 'careful'],
      [IPC.projectAutosave, null],
      [IPC.projectState, { name: null, dirty: false }],
      [IPC.projectClose],
    ]);
    expect(api.files.pathFor({} as File)).toBe('/dropped/file.tif');
  });

  it('subscribes to main-process events and unsubscribes', () => {
    const listener = vi.fn();
    for (const [subscribe, channel] of [
      [(l: () => void) => api.app.onMenuAction(l), IPC.menuAction],
      [(l: () => void) => api.settings.onChanged(l), IPC.settingsChanged],
      [(l: () => void) => api.engine.onStatus(l), IPC.engineStatusChanged],
      [(l: () => void) => api.project.onOpenPath(l), IPC.projectOpenPath],
    ] as const) {
      const unsubscribe = subscribe(listener);
      handlerFor(channel)({}, 'payload');
      expect(listener).toHaveBeenLastCalledWith('payload');
      unsubscribe();
      expect(electron.ipcRenderer.removeListener).toHaveBeenLastCalledWith(
        channel,
        handlerFor(channel),
      );
    }
  });

  it('hands engine ports to the page', () => {
    const ports = [{ name: 'port' }];
    portHandler({ ports });
    expect(postMessage).toHaveBeenCalledWith({ type: ENGINE_PORT_MESSAGE }, '*', ports);
  });
});
