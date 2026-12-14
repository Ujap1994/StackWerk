import { totalmem } from 'node:os';
import { join } from 'node:path';

import { app, ipcMain, Menu, nativeTheme, type BrowserWindow, type IpcMainEvent } from 'electron';

import {
  IPC,
  isLogLevel,
  isOpenKind,
  isSaveExtension,
  type AppInfo,
  type MenuAction,
  type SettingsSnapshot,
} from '@shared/api';
import {
  createTranslator,
  effectiveLanguage,
  systemLanguage,
  type LanguageSetting,
} from '@shared/i18n';
import { parseSettingsPatch, type SettingsPatch } from '@shared/settings';

import { EngineManager } from './engine';
import { openFrames, saveAs } from './files';
import { Log } from './log';
import { buildMenuTemplate } from './menu';
import {
  devServerUrl,
  paths,
  systemLanguagesOverride,
  testHooksEnabled,
  userDataOverride,
} from './paths';
import { handleAppScheme, registerAppScheme } from './protocol';
import { createSenderCheck, hardenApp, openExternalSafely } from './security';
import { SettingsStore } from './settings-store';
import { runSmokeTest, SMOKE_TEST_FLAG } from './smoke-test';
import { createMainWindow } from './window';

/**
 * Starts the desktop app: one instance, one window, the engine in its own
 * process. Closing the window quits the app on every operating system.
 */
export function startApp(): void {
  // Tests and screenshot automation run with an isolated profile. This must
  // happen before the single-instance lock, which lives in the profile.
  const profile = userDataOverride();
  if (profile !== undefined) {
    app.setPath('userData', profile);
  }
  app.setName('StackWerk');

  if (!app.requestSingleInstanceLock()) {
    app.quit();
    return;
  }

  const devUrl = devServerUrl();
  const isMac = process.platform === 'darwin';
  const testHooks = testHooksEnabled();
  hardenApp(devUrl);
  registerAppScheme();

  const store = new SettingsStore(join(app.getPath('userData'), 'settings.json'));
  // The theme setting drives native dialogs, the window background and the
  // interface's `prefers-color-scheme`.
  nativeTheme.themeSource = store.get().theme;
  const isTrusted = createSenderCheck(devUrl);
  let mainWindow: BrowserWindow | null = null;

  const send = (channel: string, payload: unknown): void => {
    if (mainWindow !== null && !mainWindow.isDestroyed()) {
      mainWindow.webContents.send(channel, payload);
    }
  };

  const snapshot = (): SettingsSnapshot => {
    const settings = store.get();
    const system = systemLanguage(systemLanguagesOverride() ?? app.getPreferredSystemLanguages());
    return {
      settings,
      language: effectiveLanguage(settings.language, system),
      systemLanguage: system,
    };
  };

  const engine = new EngineManager({
    hostPath: paths.engineHost,
    nativeDir: paths.nativeDir(),
    onStatus: (status) => {
      send(IPC.engineStatusChanged, status);
    },
  });

  const refreshMenu = (): void => {
    const current = snapshot();
    const template = buildMenuTemplate({
      t: createTranslator(current.language),
      isMac,
      isPackaged: app.isPackaged,
      language: current.settings.language,
      onAction: (action: MenuAction) => {
        send(IPC.menuAction, action);
      },
      onLanguage: (language: LanguageSetting) => {
        applySettings({ language });
      },
      onOpenUrl: openExternalSafely,
    });
    Menu.setApplicationMenu(Menu.buildFromTemplate(template));
  };

  const applySettings = (patch: SettingsPatch): SettingsSnapshot => {
    nativeTheme.themeSource = store.update(patch).theme;
    refreshMenu();
    const current = snapshot();
    send(IPC.settingsChanged, current);
    return current;
  };

  const appInfo = (): AppInfo => ({
    name: app.getName(),
    version: app.getVersion(),
    electron: process.versions.electron,
    chrome: process.versions.chrome,
    node: process.versions.node,
    platform: process.platform,
    arch: process.arch,
    packaged: app.isPackaged,
    memory: totalmem(),
    testHooks,
  });

  /** Registers an invoke handler that only answers our own UI. */
  const handle = (channel: string, handler: (...args: unknown[]) => unknown): void => {
    ipcMain.handle(channel, (event, ...args: unknown[]) => {
      if (!isTrusted(event.senderFrame)) {
        throw new Error('untrusted sender');
      }
      return handler(...args);
    });
  };
  /** Registers a one-way message handler that only listens to our own UI. */
  const listen = (channel: string, handler: (event: IpcMainEvent, ...args: unknown[]) => void) => {
    ipcMain.on(channel, (event, ...args: unknown[]) => {
      if (isTrusted(event.senderFrame)) {
        handler(event, ...args);
      }
    });
  };

  handle(IPC.appInfo, appInfo);
  handle(IPC.settingsGet, snapshot);
  handle(IPC.settingsSet, (patch) => applySettings(parseSettingsPatch(patch)));
  handle(IPC.engineStatus, () => engine.getStatus());
  listen(IPC.engineRequestPort, (event) => {
    engine.connect(event.sender);
  });
  listen(IPC.openExternal, (_event, url) => {
    openExternalSafely(url);
  });
  const log = new Log(app.getPath('logs'));
  handle(IPC.filesOpen, (kind) =>
    isOpenKind(kind) && mainWindow !== null ? openFrames(mainWindow, kind) : [],
  );
  handle(IPC.filesSaveAs, (defaultPath, extension) =>
    typeof defaultPath === 'string' && isSaveExtension(extension) && mainWindow !== null
      ? saveAs(mainWindow, defaultPath, extension)
      : null,
  );
  listen(IPC.logWrite, (_event, level, message) => {
    if (isLogLevel(level) && typeof message === 'string') {
      log.write(level, message);
    }
  });
  if (testHooks) {
    listen(IPC.testCrashEngine, () => {
      engine.crashForTest();
    });
  }

  app.on('second-instance', () => {
    if (mainWindow !== null) {
      if (mainWindow.isMinimized()) {
        mainWindow.restore();
      }
      mainWindow.focus();
    }
  });
  // One window: closing it ends the app, on macOS too.
  app.on('window-all-closed', () => {
    app.quit();
  });
  app.on('will-quit', () => {
    engine.stop();
  });

  void app.whenReady().then(() => {
    if (devUrl === undefined) {
      handleAppScheme(paths.renderer);
    }
    if (isMac && !app.isPackaged) {
      app.dock?.setIcon(paths.devDockIcon);
    }
    refreshMenu();
    engine.start();
    const window = createMainWindow(devUrl, app.isPackaged);
    mainWindow = window;
    window.on('closed', () => {
      mainWindow = null;
    });
    if (process.argv.includes(SMOKE_TEST_FLAG)) {
      runSmokeTest(window);
    }
  });
}
