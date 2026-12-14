/**
 * A fake `electron` module for unit tests of the main process and the
 * preload script. Every test file that imports Electron code mocks the
 * module with this one and calls `resetElectron()` before each test.
 */
import { EventEmitter } from 'node:events';

import { vi } from 'vitest';

type Listener = (...args: unknown[]) => unknown;

export class FakeWebContents extends EventEmitter {
  send = vi.fn();
  postMessage = vi.fn();
  executeJavaScript = vi.fn((_script: string): Promise<unknown> => Promise.resolve(''));
  setWindowOpenHandler = vi.fn();
}

export class FakeBrowserWindow extends EventEmitter {
  static instances: FakeBrowserWindow[] = [];
  readonly webContents = new FakeWebContents();
  destroyed = false;
  minimized = false;
  loadURL = vi.fn((_url: string) => Promise.resolve());
  maximize = vi.fn();
  show = vi.fn();
  restore = vi.fn();
  focus = vi.fn();
  setTitle = vi.fn();
  setDocumentEdited = vi.fn();
  /** Like Electron: `close` handlers may prevent the window from closing. */
  close = vi.fn(() => {
    let prevented = false as boolean;
    this.emit('close', {
      preventDefault: () => {
        prevented = true;
      },
    });
    if (!prevented) {
      this.destroyed = true;
      this.emit('closed');
    }
  });

  constructor(readonly options: Record<string, unknown>) {
    super();
    FakeBrowserWindow.instances.push(this);
  }

  isDestroyed(): boolean {
    return this.destroyed;
  }

  isMinimized(): boolean {
    return this.minimized;
  }
}

export class FakeChild extends EventEmitter {
  postMessage = vi.fn();
  kill = vi.fn();
}

export class MessageChannelMain {
  readonly port1 = { name: 'port1' };
  readonly port2 = { name: 'port2' };
}

function createDock(): { setIcon: ReturnType<typeof vi.fn> } | undefined {
  return { setIcon: vi.fn() };
}

function createApp() {
  let resolveReady: () => void = () => undefined;
  const ready = new Promise<void>((resolve) => {
    resolveReady = resolve;
  });
  return Object.assign(new EventEmitter(), {
    isPackaged: false,
    setPath: vi.fn(),
    getPath: vi.fn((_name: string) => '/profile'),
    setName: vi.fn(),
    getName: vi.fn(() => 'StackWerk'),
    getVersion: vi.fn(() => '1.2.3'),
    requestSingleInstanceLock: vi.fn(() => true),
    quit: vi.fn(),
    exit: vi.fn(),
    enableSandbox: vi.fn(),
    getPreferredSystemLanguages: vi.fn((): string[] => ['en-US']),
    whenReady: vi.fn(() => ready),
    dock: createDock(),
    /** Test helper: resolves `whenReady()`. */
    makeReady: () => {
      resolveReady();
      return ready;
    },
  });
}

function createIpcMain() {
  const handlers = new Map<string, Listener>();
  const listeners = new Map<string, Listener>();
  return {
    handlers,
    listeners,
    handle: vi.fn((channel: string, handler: Listener) => {
      handlers.set(channel, handler);
    }),
    on: vi.fn((channel: string, listener: Listener) => {
      listeners.set(channel, listener);
    }),
  };
}

function createSession() {
  return {
    defaultSession: {
      setPermissionRequestHandler: vi.fn(),
      setPermissionCheckHandler: vi.fn(),
      webRequest: { onHeadersReceived: vi.fn() },
    },
  };
}

function createIpcRenderer() {
  return {
    invoke: vi.fn((..._args: unknown[]) => Promise.resolve('invoked')),
    send: vi.fn(),
    on: vi.fn(),
    removeListener: vi.fn(),
  };
}

export let app = createApp();
export let ipcMain = createIpcMain();
export let session = createSession();
export let ipcRenderer = createIpcRenderer();
export const BrowserWindow = FakeBrowserWindow;
export const nativeTheme = { shouldUseDarkColors: false, themeSource: 'system' };
export const Menu = {
  setApplicationMenu: vi.fn(),
  buildFromTemplate: vi.fn((template: unknown[]) => ({ template })),
};
export const utilityProcess = { fork: vi.fn((..._args: unknown[]) => new FakeChild()) };
export const protocol = { registerSchemesAsPrivileged: vi.fn(), handle: vi.fn() };
export const net = { fetch: vi.fn() };
export const shell = { openExternal: vi.fn(() => Promise.resolve()) };
export const contextBridge = { exposeInMainWorld: vi.fn() };
export const dialog = {
  showOpenDialog: vi.fn((..._args: unknown[]) =>
    Promise.resolve({ canceled: true, filePaths: [] as string[] }),
  ),
  showSaveDialog: vi.fn((..._args: unknown[]) =>
    Promise.resolve({ canceled: true, filePath: undefined as string | undefined }),
  ),
  showMessageBox: vi.fn((..._args: unknown[]) => Promise.resolve({ response: 2 })),
};
export const webUtils = { getPathForFile: vi.fn((..._args: unknown[]) => '/dropped/file.tif') };

/** Fresh fakes for the next test. */
export function resetElectron(): void {
  app = createApp();
  ipcMain = createIpcMain();
  session = createSession();
  ipcRenderer = createIpcRenderer();
  FakeBrowserWindow.instances = [];
  nativeTheme.shouldUseDarkColors = false;
  nativeTheme.themeSource = 'system';
  for (const fake of [
    Menu.setApplicationMenu,
    Menu.buildFromTemplate,
    utilityProcess.fork,
    protocol.registerSchemesAsPrivileged,
    protocol.handle,
    shell.openExternal,
    contextBridge.exposeInMainWorld,
  ]) {
    fake.mockClear();
  }
  net.fetch.mockReset();
  dialog.showOpenDialog.mockClear();
  dialog.showSaveDialog.mockClear();
  dialog.showMessageBox.mockClear();
  webUtils.getPathForFile.mockClear();
}
