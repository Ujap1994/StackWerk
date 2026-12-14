import { existsSync, mkdirSync, mkdtempSync, readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import type { MenuItemConstructorOptions } from 'electron';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { IPC } from '@shared/api';
import { DEFAULT_SETTINGS } from '@shared/settings';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { startApp } = await import('./app');

const TRUSTED = { senderFrame: { url: 'app://stackwerk/index.html' } };
const UNTRUSTED = { senderFrame: { url: 'https://evil.example/' } };
const INFO = { name: 'E', version: '1', os: 'linux', arch: 'x86_64', threads: 2, debug: false };
const realPlatform = process.platform;

function setPlatform(platform: string): void {
  Object.defineProperty(process, 'platform', { value: platform });
}

function invoke(channel: string, ...args: unknown[]): unknown {
  const handler = electron.ipcMain.handlers.get(channel);
  if (handler === undefined) {
    throw new Error(`no handler for ${channel}`);
  }
  return handler(TRUSTED, ...args);
}

function sendFrom(event: object, channel: string, ...args: unknown[]): void {
  electron.ipcMain.listeners.get(channel)?.(event, ...args);
}

function lastMenu(): MenuItemConstructorOptions[] {
  const calls = electron.Menu.buildFromTemplate.mock.calls;
  return calls[calls.length - 1]?.[0] as MenuItemConstructorOptions[];
}

function menuItem(path: string[]): MenuItemConstructorOptions {
  let level = lastMenu();
  let found: MenuItemConstructorOptions | undefined;
  for (const label of path) {
    found = level.find((item) => item.label === label);
    level = (found?.submenu ?? []) as MenuItemConstructorOptions[];
  }
  return found!;
}

async function startReady() {
  startApp();
  await electron.app.makeReady();
  await Promise.resolve();
  const window = electron.FakeBrowserWindow.instances[0]!;
  const child = electron.utilityProcess.fork.mock.results[0]?.value as electron.FakeChild;
  return { window, child };
}

describe('startApp', () => {
  beforeEach(() => {
    electron.resetElectron();
    const profile = mkdtempSync(join(tmpdir(), 'stackwerk-app-'));
    electron.app.getPath.mockReturnValue(profile);
    vi.stubEnv('STACKWERK_USER_DATA_DIR', '');
    vi.stubEnv('STACKWERK_TEST_HOOKS', '');
    vi.stubEnv('STACKWERK_SYSTEM_LANGUAGES', '');
    vi.stubEnv('ELECTRON_RENDERER_URL', '');
    setPlatform('linux');
  });

  afterEach(() => {
    vi.unstubAllEnvs();
    setPlatform(realPlatform);
  });

  it('uses the profile override and the app name', () => {
    vi.stubEnv('STACKWERK_USER_DATA_DIR', '/tmp/e2e-profile');
    startApp();
    expect(electron.app.setPath).toHaveBeenCalledWith('userData', '/tmp/e2e-profile');
    expect(electron.app.setName).toHaveBeenCalledWith('StackWerk');
  });

  it('quits when another instance is already running', () => {
    electron.app.requestSingleInstanceLock.mockReturnValue(false);
    startApp();
    expect(electron.app.setPath).not.toHaveBeenCalled();
    expect(electron.app.quit).toHaveBeenCalled();
    expect(electron.ipcMain.handle).not.toHaveBeenCalled();
  });

  it('answers our own UI only', () => {
    startApp();
    const handler = electron.ipcMain.handlers.get(IPC.appInfo);
    expect(() => handler?.(UNTRUSTED)).toThrow('untrusted sender');
    expect(invoke(IPC.appInfo)).toMatchObject({
      name: 'StackWerk',
      version: '1.2.3',
      platform: 'linux',
      packaged: false,
      testHooks: false,
    });
    expect((invoke(IPC.appInfo) as { memory: number }).memory).toBeGreaterThan(0);
    sendFrom(UNTRUSTED, IPC.openExternal, 'https://github.com/Ujap1994/StackWerk');
    expect(electron.shell.openExternal).not.toHaveBeenCalled();
    sendFrom(TRUSTED, IPC.openExternal, 'https://github.com/Ujap1994/StackWerk');
    expect(electron.shell.openExternal).toHaveBeenCalledTimes(1);
  });

  it('resolves the language from the settings and the system', () => {
    electron.app.getPreferredSystemLanguages.mockReturnValue(['de-DE']);
    startApp();
    expect(invoke(IPC.settingsGet)).toEqual({
      settings: DEFAULT_SETTINGS,
      language: 'de',
      systemLanguage: 'de',
    });
    expect(invoke(IPC.settingsSet, { language: 'en', bogus: 1 })).toMatchObject({
      settings: { language: 'en' },
      language: 'en',
    });
  });

  it('applies the theme setting to the whole app', () => {
    startApp();
    expect(electron.nativeTheme.themeSource).toBe('dark');
    invoke(IPC.settingsSet, { theme: 'light' });
    expect(electron.nativeTheme.themeSource).toBe('light');
    invoke(IPC.settingsSet, { accent: 'blue' });
    expect(electron.nativeTheme.themeSource).toBe('light');
  });

  it('uses the system languages of the test hook', () => {
    vi.stubEnv('STACKWERK_TEST_HOOKS', '1');
    vi.stubEnv('STACKWERK_SYSTEM_LANGUAGES', 'de-AT');
    startApp();
    expect(invoke(IPC.settingsGet)).toMatchObject({ systemLanguage: 'de' });
    expect(electron.ipcMain.listeners.has(IPC.testCrashEngine)).toBe(true);
  });

  it('opens and saves files only with a window and valid arguments', async () => {
    startApp();
    expect(invoke(IPC.filesOpen, 'files')).toEqual([]);
    expect(invoke(IPC.filesSaveAs, '/a.tif', 'tif')).toBeNull();
    await startReady();
    electron.dialog.showOpenDialog.mockResolvedValueOnce({
      canceled: false,
      filePaths: ['/a.tif'],
    });
    await expect(invoke(IPC.filesOpen, 'files')).resolves.toEqual(['/a.tif']);
    expect(invoke(IPC.filesOpen, 'nothing')).toEqual([]);
    electron.dialog.showSaveDialog.mockResolvedValueOnce({ canceled: false, filePath: '/r.png' });
    await expect(invoke(IPC.filesSaveAs, '/r.png', 'png')).resolves.toBe('/r.png');
    expect(invoke(IPC.filesSaveAs, 3, 'png')).toBeNull();
    expect(invoke(IPC.filesSaveAs, '/r.exe', 'exe')).toBeNull();
  });

  it('opens and saves projects and remembers them', async () => {
    const { window } = await startReady();
    const profile = electron.app.getPath('userData');
    const file = join(profile, 'Bee.stackwerk');
    const frame = join(profile, 'a.tif');
    const session = {
      frames: [{ path: frame, included: true }],
      fusion: { preset: null, method: 'weighted' },
      selected: 0,
    };
    expect(await invoke(IPC.projectSave, { frames: 'x' }, null)).toBeNull();
    // Save As: cancelled, then chosen.
    await expect(invoke(IPC.projectSave, session, null)).resolves.toBeNull();
    electron.dialog.showSaveDialog.mockResolvedValueOnce({ canceled: false, filePath: file });
    await expect(invoke(IPC.projectSave, session, null)).resolves.toBe(file);
    await expect(invoke(IPC.projectSave, session, file)).resolves.toBe(file);
    expect(JSON.parse(readFileSync(file, 'utf8'))).toMatchObject({ frames: [{ path: 'a.tif' }] });
    // Open: cancelled, chosen, from the recent list.
    await expect(invoke(IPC.projectOpen)).resolves.toBeNull();
    electron.dialog.showOpenDialog.mockResolvedValueOnce({ canceled: false, filePaths: [file] });
    await expect(invoke(IPC.projectOpen)).resolves.toEqual({
      path: file,
      project: session,
      missing: [frame],
    });
    await expect(invoke(IPC.projectOpen, file)).resolves.toMatchObject({ path: file });
    (menuItem(['File', 'Open Recent', file]).click as () => void)();
    expect(window.webContents.send).toHaveBeenCalledWith(IPC.projectOpenPath, file);
    (menuItem(['File', 'Open Recent', 'Clear Menu']).click as () => void)();
    expect(menuItem(['File', 'Open Recent', 'No Recent Projects'])).toBeDefined();
    // Asking before changes are lost.
    electron.dialog.showMessageBox.mockResolvedValueOnce({ response: 0 });
    await expect(invoke(IPC.projectConfirm, 'Bee')).resolves.toBe('save');
    expect(electron.dialog.showMessageBox).toHaveBeenLastCalledWith(
      window,
      expect.objectContaining({ message: 'Do you want to save the changes to “Bee”?' }),
    );
    electron.dialog.showMessageBox.mockResolvedValueOnce({ response: 1 });
    await expect(invoke(IPC.projectConfirm, null)).resolves.toBe('discard');
    expect(electron.dialog.showMessageBox).toHaveBeenLastCalledWith(
      window,
      expect.objectContaining({ message: 'Do you want to save the new project?' }),
    );
    // Without a window nothing is asked.
    window.emit('closed');
    expect(await invoke(IPC.projectOpen)).toBeNull();
    expect(await invoke(IPC.projectSave, session, null)).toBeNull();
    expect(await invoke(IPC.projectConfirm, 'x')).toBe('cancel');
  });

  it('shows the project in the title and asks before closing with changes', async () => {
    setPlatform('darwin');
    const { window } = await startReady();
    sendFrom(TRUSTED, IPC.projectState, { name: 'Bee', dirty: true });
    expect(window.setTitle).toHaveBeenLastCalledWith('• Bee — StackWerk');
    expect(window.setDocumentEdited).toHaveBeenLastCalledWith(true);
    sendFrom(TRUSTED, IPC.projectState, { name: 3, dirty: true });
    sendFrom(TRUSTED, IPC.projectState, null);
    expect(window.setTitle).toHaveBeenCalledTimes(1);
    // The UI is asked first; it closes the window when it is done.
    window.close();
    expect(window.webContents.send).toHaveBeenCalledWith(IPC.menuAction, 'close');
    expect(window.destroyed).toBe(false);
    sendFrom(TRUSTED, IPC.projectClose);
    expect(window.destroyed).toBe(true);
    // Without a window, state messages are ignored and closing does nothing.
    sendFrom(TRUSTED, IPC.projectState, { name: null, dirty: false });
    sendFrom(TRUSTED, IPC.projectClose);
  });

  it('closes a window without changes at once, with a plain title', async () => {
    const { window } = await startReady();
    sendFrom(TRUSTED, IPC.projectState, { name: null, dirty: false });
    expect(window.setTitle).toHaveBeenLastCalledWith('StackWerk');
    expect(window.setDocumentEdited).not.toHaveBeenCalled();
    window.close();
    expect(window.destroyed).toBe(true);
  });

  it('keeps a recovery copy of unsaved work until a clean end', async () => {
    await startReady();
    const profile = electron.app.getPath('userData');
    const recovery = join(profile, 'recovery.stackwerk');
    const session = {
      frames: [{ path: join(profile, 'a.tif'), included: true }],
      fusion: { preset: 'insects', method: 'pyramid' },
      selected: 0,
    };
    await expect(invoke(IPC.projectRecovery)).resolves.toBeNull();
    sendFrom(TRUSTED, IPC.projectAutosave, { path: '/p/Bee.stackwerk', project: session });
    await vi.waitFor(() => {
      expect(existsSync(recovery)).toBe(true);
    });
    await expect(invoke(IPC.projectRecovery)).resolves.toMatchObject({
      path: '/p/Bee.stackwerk',
      project: session,
    });
    sendFrom(TRUSTED, IPC.projectAutosave, { path: 3, project: session });
    await vi.waitFor(async () => {
      await expect(invoke(IPC.projectRecovery)).resolves.toMatchObject({ path: null });
    });
    // Anything else removes it.
    sendFrom(TRUSTED, IPC.projectAutosave, null);
    await vi.waitFor(() => {
      expect(existsSync(recovery)).toBe(false);
    });
    sendFrom(TRUSTED, IPC.projectAutosave, { project: session });
    await vi.waitFor(() => {
      expect(existsSync(recovery)).toBe(true);
    });
    electron.app.emit('will-quit');
    expect(existsSync(recovery)).toBe(false);
  });

  it('logs when the recovery copy cannot be written', async () => {
    await startReady();
    const profile = electron.app.getPath('userData');
    // A folder where the file should be.
    mkdirSync(join(profile, 'recovery.stackwerk.tmp'));
    sendFrom(TRUSTED, IPC.projectAutosave, {
      path: null,
      project: { frames: [], fusion: { preset: null, method: 'pyramid' }, selected: 0 },
    });
    await vi.waitFor(() => {
      expect(readFileSync(join(profile, 'stackwerk.log'), 'utf8')).toContain('autosave');
    });
  });

  it('writes valid log lines from our UI', () => {
    const profile = mkdtempSync(join(tmpdir(), 'stackwerk-logs-'));
    electron.app.getPath.mockReturnValue(profile);
    startApp();
    sendFrom(TRUSTED, IPC.logWrite, 'error', 'render failed');
    sendFrom(TRUSTED, IPC.logWrite, 'debug', 'ignored');
    sendFrom(TRUSTED, IPC.logWrite, 'info', 42);
    const text = readFileSync(join(profile, 'stackwerk.log'), 'utf8');
    expect(text).toContain('ERROR render failed');
    expect(text).not.toContain('ignored');
    expect(text.trim().split('\n')).toHaveLength(1);
  });

  it('starts the engine, the menu and the window when ready', async () => {
    const { window, child } = await startReady();
    expect(electron.protocol.handle).toHaveBeenCalledWith('app', expect.any(Function));
    expect(electron.Menu.setApplicationMenu).toHaveBeenCalled();
    expect(window.loadURL).toHaveBeenCalledWith('app://stackwerk/index.html');
    expect(electron.app.dock?.setIcon).not.toHaveBeenCalled();

    child.emit('message', { type: 'ready', info: INFO });
    expect(window.webContents.send).toHaveBeenCalledWith(
      IPC.engineStatusChanged,
      expect.objectContaining({ state: 'running' }),
    );
    expect(invoke(IPC.engineStatus)).toMatchObject({ state: 'running', info: INFO });

    const sender = new electron.FakeWebContents();
    sendFrom({ ...TRUSTED, sender }, IPC.engineRequestPort);
    expect(sender.postMessage).toHaveBeenCalledWith(IPC.enginePort, null, [{ name: 'port1' }]);
  });

  it('uses the dev server and the dock icon in macOS development', async () => {
    setPlatform('darwin');
    vi.stubEnv('ELECTRON_RENDERER_URL', 'http://localhost:5173/');
    const { window } = await startReady();
    expect(electron.protocol.handle).not.toHaveBeenCalled();
    expect(window.loadURL).toHaveBeenCalledWith('http://localhost:5173/');
    expect(electron.app.dock?.setIcon).toHaveBeenCalled();
    expect(lastMenu()[0]?.label).toBe('StackWerk');
  });

  it('skips the dock icon in packaged macOS builds', async () => {
    setPlatform('darwin');
    electron.app.isPackaged = true;
    Object.defineProperty(process, 'resourcesPath', { value: '/res', configurable: true });
    await startReady();
    expect(electron.app.dock?.setIcon).not.toHaveBeenCalled();
    expect(electron.utilityProcess.fork).toHaveBeenCalledWith(
      expect.any(String),
      [],
      expect.objectContaining({
        env: expect.objectContaining({ STACKWERK_NATIVE_DIR: join('/res', 'native') }) as unknown,
      }),
    );
  });

  it('copes with a missing dock', async () => {
    setPlatform('darwin');
    electron.app.dock = undefined;
    await startReady();
    expect(electron.Menu.setApplicationMenu).toHaveBeenCalled();
  });

  it('forwards menu actions and language changes', async () => {
    const { window } = await startReady();
    (menuItem(['Help', 'About StackWerk']).click as () => void)();
    expect(window.webContents.send).toHaveBeenCalledWith(IPC.menuAction, 'about');

    (menuItem(['View', 'Language', 'Deutsch']).click as () => void)();
    expect(window.webContents.send).toHaveBeenCalledWith(
      IPC.settingsChanged,
      expect.objectContaining({ language: 'de' }),
    );
    expect(lastMenu().map((menu) => menu.label)).toContain('Hilfe');

    (menuItem(['Hilfe', 'Dokumentation']).click as () => void)();
    expect(electron.shell.openExternal).toHaveBeenCalledWith(
      'https://ujap1994.github.io/StackWerk/',
    );
  });

  it('sends nothing to a closed window', async () => {
    const { window } = await startReady();
    window.destroyed = true;
    invoke(IPC.settingsSet, { language: 'de' });
    window.emit('closed');
    invoke(IPC.settingsSet, { language: 'en' });
    expect(window.webContents.send).not.toHaveBeenCalled();
  });

  it('focuses the window when a second instance starts', async () => {
    startApp();
    electron.app.emit('second-instance');
    await electron.app.makeReady();
    await Promise.resolve();
    const window = electron.FakeBrowserWindow.instances[0]!;
    electron.app.emit('second-instance');
    expect(window.restore).not.toHaveBeenCalled();
    expect(window.focus).toHaveBeenCalledTimes(1);
    window.minimized = true;
    electron.app.emit('second-instance');
    expect(window.restore).toHaveBeenCalled();
  });

  it('quits when the window closes and stops the engine', async () => {
    const { child } = await startReady();
    electron.app.emit('window-all-closed');
    expect(electron.app.quit).toHaveBeenCalled();
    electron.app.emit('will-quit');
    expect(child.kill).toHaveBeenCalled();
  });

  it('crashes the engine through the test hook', async () => {
    vi.stubEnv('STACKWERK_TEST_HOOKS', '1');
    const { child } = await startReady();
    sendFrom(TRUSTED, IPC.testCrashEngine);
    expect(child.postMessage).toHaveBeenCalledWith({ type: 'test-crash' });
  });

  it('runs the smoke test when asked to', async () => {
    vi.useFakeTimers();
    process.argv.push('--smoke-test');
    try {
      const { window } = await startReady();
      await vi.advanceTimersByTimeAsync(300);
      expect(window.webContents.executeJavaScript).toHaveBeenCalled();
    } finally {
      process.argv.pop();
      vi.useRealTimers();
    }
  });
});
