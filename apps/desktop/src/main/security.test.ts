import { beforeEach, describe, expect, it, vi } from 'vitest';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { createSenderCheck, hardenApp, openExternalSafely } = await import('./security');
const { DEVELOPMENT_CSP } = await import('./protocol');

type Callback = (...args: unknown[]) => unknown;

function frame(url: string) {
  return { url } as Electron.WebFrameMain;
}

describe('openExternalSafely', () => {
  beforeEach(() => {
    electron.resetElectron();
  });

  it('opens project pages only', () => {
    openExternalSafely('https://github.com/Ujap1994/StackWerk');
    openExternalSafely('https://evil.example/');
    openExternalSafely(42);
    expect(electron.shell.openExternal).toHaveBeenCalledTimes(1);
  });
});

describe('createSenderCheck', () => {
  it('trusts the app origin and the dev server only', () => {
    const production = createSenderCheck(undefined);
    expect(production(frame('app://stackwerk/index.html'))).toBe(true);
    expect(production(frame('http://localhost:5173/'))).toBe(false);
    expect(production(frame('nonsense'))).toBe(false);
    expect(production(null)).toBe(false);

    const development = createSenderCheck('http://localhost:5173/');
    expect(development(frame('http://localhost:5173/index.html'))).toBe(true);
    expect(createSenderCheck('not a url')(frame('app://stackwerk/'))).toBe(true);
  });
});

describe('hardenApp', () => {
  beforeEach(() => {
    electron.resetElectron();
  });

  function contents() {
    const webContents = new electron.FakeWebContents();
    electron.app.emit('web-contents-created', {}, webContents);
    return webContents;
  }

  it('enables the sandbox and blocks new windows, navigation and webviews', () => {
    hardenApp(undefined);
    expect(electron.app.enableSandbox).toHaveBeenCalled();
    const webContents = contents();

    const openHandler = webContents.setWindowOpenHandler.mock.calls[0]?.[0] as Callback;
    expect(openHandler({ url: 'https://github.com/Ujap1994/StackWerk' })).toEqual({
      action: 'deny',
    });
    expect(electron.shell.openExternal).toHaveBeenCalledTimes(1);

    const navigate = (url: string) => {
      const event = { preventDefault: vi.fn() };
      webContents.emit('will-navigate', event, url);
      return event.preventDefault.mock.calls.length > 0;
    };
    expect(navigate('https://evil.example/')).toBe(true);
    expect(navigate('nonsense')).toBe(true);
    expect(navigate('app://stackwerk/index.html')).toBe(false);

    const webview = { preventDefault: vi.fn() };
    webContents.emit('will-attach-webview', webview);
    expect(webview.preventDefault).toHaveBeenCalled();
  });

  it('denies every permission and keeps the strict policy in production', async () => {
    hardenApp(undefined);
    await electron.app.makeReady();
    const ses = electron.session.defaultSession;
    const request = ses.setPermissionRequestHandler.mock.calls[0]?.[0] as Callback;
    const answer = vi.fn();
    request({}, 'camera', answer);
    expect(answer).toHaveBeenCalledWith(false);
    const check = ses.setPermissionCheckHandler.mock.calls[0]?.[0] as Callback;
    expect(check()).toBe(false);
    expect(ses.webRequest.onHeadersReceived).not.toHaveBeenCalled();
  });

  it('relaxes the policy for the dev server only', async () => {
    hardenApp('http://localhost:5173/');
    await electron.app.makeReady();
    const onHeaders = electron.session.defaultSession.webRequest.onHeadersReceived.mock
      .calls[0]?.[0] as Callback;
    const callback = vi.fn();
    onHeaders({ responseHeaders: { A: ['b'] } }, callback);
    expect(callback).toHaveBeenCalledWith({
      responseHeaders: { A: ['b'], 'Content-Security-Policy': [DEVELOPMENT_CSP] },
    });
  });
});
