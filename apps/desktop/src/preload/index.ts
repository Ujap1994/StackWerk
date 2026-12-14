/// <reference lib="dom" />
/**
 * Preload script: the only bridge between the sandboxed UI and the main
 * process. It exposes a small, typed API as `window.stackwerk` and nothing else.
 */
import { contextBridge, ipcRenderer, webUtils, type IpcRendererEvent } from 'electron';

import {
  ENGINE_PORT_MESSAGE,
  IPC,
  type AppInfo,
  type DiscardChoice,
  type SettingsSnapshot,
  type StackWerkApi,
  type Unsubscribe,
} from '@shared/api';
import type { EngineStatus } from '@shared/engine';
import type { OpenedProject, Recovery } from '@shared/project';

/**
 * Subscribes to a main-process event. The payload type is fixed by the
 * `StackWerkApi` signature that each caller implements.
 */
function subscribe(channel: string, listener: (payload: never) => void): Unsubscribe {
  const handler = (_event: IpcRendererEvent, payload: unknown): void => {
    listener(payload as never);
  };
  ipcRenderer.on(channel, handler);
  return () => {
    ipcRenderer.removeListener(channel, handler);
  };
}

export const api: StackWerkApi = {
  app: {
    info: () => ipcRenderer.invoke(IPC.appInfo) as Promise<AppInfo>,
    openExternal: (url) => {
      ipcRenderer.send(IPC.openExternal, url);
    },
    onMenuAction: (listener) => subscribe(IPC.menuAction, listener),
  },
  settings: {
    get: () => ipcRenderer.invoke(IPC.settingsGet) as Promise<SettingsSnapshot>,
    set: (patch) => ipcRenderer.invoke(IPC.settingsSet, patch) as Promise<SettingsSnapshot>,
    onChanged: (listener) => subscribe(IPC.settingsChanged, listener),
  },
  files: {
    open: (kind) => ipcRenderer.invoke(IPC.filesOpen, kind) as Promise<string[]>,
    saveAs: (defaultPath, extension) =>
      ipcRenderer.invoke(IPC.filesSaveAs, defaultPath, extension) as Promise<string | null>,
    pathFor: (file) => webUtils.getPathForFile(file),
  },
  project: {
    open: (path) => ipcRenderer.invoke(IPC.projectOpen, path) as Promise<OpenedProject | null>,
    save: (project, path) =>
      ipcRenderer.invoke(IPC.projectSave, project, path) as Promise<string | null>,
    confirmDiscard: (name) =>
      ipcRenderer.invoke(IPC.projectConfirm, name) as Promise<DiscardChoice>,
    autosave: (recovery) => {
      ipcRenderer.send(IPC.projectAutosave, recovery);
    },
    recovery: () =>
      ipcRenderer.invoke(IPC.projectRecovery) as Promise<
        (Recovery & { readonly missing: readonly string[] }) | null
      >,
    setState: (state) => {
      ipcRenderer.send(IPC.projectState, state);
    },
    close: () => {
      ipcRenderer.send(IPC.projectClose);
    },
    onOpenPath: (listener) => subscribe(IPC.projectOpenPath, listener),
  },
  log: (level, message) => {
    ipcRenderer.send(IPC.logWrite, level, message);
  },
  engine: {
    status: () => ipcRenderer.invoke(IPC.engineStatus) as Promise<EngineStatus>,
    onStatus: (listener) => subscribe(IPC.engineStatusChanged, listener),
    requestPort: () => {
      ipcRenderer.send(IPC.engineRequestPort);
    },
    crashForTest: () => {
      ipcRenderer.send(IPC.testCrashEngine);
    },
  },
};

// MessagePorts cannot cross the context bridge as values; hand them over to
// the page with window.postMessage instead (see Electron's MessagePort guide).
ipcRenderer.on(IPC.enginePort, (event) => {
  window.postMessage({ type: ENGINE_PORT_MESSAGE }, '*', event.ports);
});

contextBridge.exposeInMainWorld('stackwerk', api);
