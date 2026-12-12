import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { runSmokeTest } = await import('./smoke-test');

describe('smoke test', () => {
  let output: string[];

  beforeEach(() => {
    electron.resetElectron();
    vi.useFakeTimers();
    output = [];
    vi.spyOn(process.stdout, 'write').mockImplementation((text) => {
      output.push(String(text));
      return true;
    });
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  function window() {
    return new electron.FakeBrowserWindow({});
  }

  it('passes once the UI reports a ready engine', async () => {
    const win = window();
    win.webContents.executeJavaScript
      .mockResolvedValueOnce('starting')
      .mockResolvedValueOnce('ready')
      .mockResolvedValue('ready');
    runSmokeTest(win as never, 10_000, 100);
    await vi.advanceTimersByTimeAsync(100);
    expect(electron.app.exit).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(300);
    expect(electron.app.exit).toHaveBeenCalledTimes(1);
    expect(electron.app.exit).toHaveBeenCalledWith(0);
    expect(output).toEqual(['SMOKE_OK StackWerk 1.2.3\n']);
  });

  it('finishes once even when several checks answer late', async () => {
    const win = window();
    win.webContents.executeJavaScript.mockImplementation(
      () =>
        new Promise((resolve) => {
          setTimeout(() => {
            resolve('ready');
          }, 250);
        }),
    );
    runSmokeTest(win as never, 10_000, 100);
    await vi.advanceTimersByTimeAsync(600);
    expect(electron.app.exit).toHaveBeenCalledTimes(1);
    expect(output).toEqual(['SMOKE_OK StackWerk 1.2.3\n']);
  });

  it('fails when the engine never becomes ready', async () => {
    const win = window();
    win.webContents.executeJavaScript.mockResolvedValue('failed');
    runSmokeTest(win as never, 250, 100);
    await vi.advanceTimersByTimeAsync(400);
    expect(electron.app.exit).toHaveBeenCalledWith(1);
    expect(output).toEqual(['SMOKE_FAIL engine state "failed"\n']);
  });

  it('fails when the page cannot be queried', async () => {
    const win = window();
    win.webContents.executeJavaScript.mockRejectedValue(new Error('no page'));
    runSmokeTest(win as never, 150, 100);
    await vi.advanceTimersByTimeAsync(100);
    expect(electron.app.exit).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(100);
    expect(output).toEqual(['SMOKE_FAIL Error: no page\n']);
  });

  it('fails when the window is closed', async () => {
    const win = window();
    win.destroyed = true;
    runSmokeTest(win as never, 1000, 100);
    await vi.advanceTimersByTimeAsync(100);
    expect(output).toEqual(['SMOKE_FAIL window closed\n']);
  });
});
