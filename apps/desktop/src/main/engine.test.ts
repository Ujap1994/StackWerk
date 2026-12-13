import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { EngineStatus } from '@shared/engine';

import * as electron from '../../test/electron-mock';

vi.mock('electron', () => import('../../test/electron-mock'));

const { EngineManager } = await import('./engine');

const INFO = { name: 'E', version: '1', os: 'macos', arch: 'aarch64', threads: 8, debug: true };

function setup(options: { maxRestarts?: number } = {}) {
  const statuses: EngineStatus[] = [];
  const manager = new EngineManager({
    hostPath: '/out/main/engine-host.js',
    nativeDir: '/native',
    onStatus: (status) => statuses.push(status),
    restartDelayMs: 10,
    ...options,
  });
  const child = (index: number) =>
    electron.utilityProcess.fork.mock.results[index]?.value as electron.FakeChild;
  return { manager, statuses, child };
}

describe('EngineManager', () => {
  beforeEach(() => {
    electron.resetElectron();
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('starts the host with the native directory and reports running', () => {
    const { manager, statuses, child } = setup();
    expect(manager.getStatus().state).toBe('stopped');
    manager.start();
    expect(electron.utilityProcess.fork).toHaveBeenCalledWith(
      '/out/main/engine-host.js',
      [],
      expect.objectContaining({
        env: expect.objectContaining({
          STACKWERK_NATIVE_DIR: '/native',
          MallocLargeCache: '0',
        }) as unknown,
      }),
    );
    expect(manager.getStatus()).toMatchObject({ state: 'starting', generation: 1 });
    child(0).emit('message', { type: 'ready', info: INFO });
    expect(manager.getStatus()).toMatchObject({ state: 'running', info: INFO });
    expect(statuses.map((status) => status.state)).toEqual(['starting', 'running']);
  });

  it('connects windows only while running', () => {
    const { manager, child } = setup();
    const target = new electron.FakeWebContents();
    expect(manager.connect(target as never)).toBe(false);
    manager.start();
    expect(manager.connect(target as never)).toBe(false);
    child(0).emit('message', { type: 'ready', info: INFO });
    expect(manager.connect(target as never)).toBe(true);
    expect(child(0).postMessage).toHaveBeenCalledWith({ type: 'connect' }, [{ name: 'port2' }]);
    expect(target.postMessage).toHaveBeenCalledWith('engine:port', null, [{ name: 'port1' }]);
  });

  it('restarts after a crash and gives up after too many', () => {
    const { manager, child } = setup({ maxRestarts: 1 });
    manager.start();
    child(0).emit('message', { type: 'ready', info: INFO });
    child(0).emit('exit', 70);
    expect(manager.getStatus()).toMatchObject({ state: 'restarting', restarts: 1 });
    vi.advanceTimersByTime(10);
    expect(manager.getStatus()).toMatchObject({ state: 'restarting', generation: 2 });
    child(1).emit('exit', 70);
    expect(manager.getStatus()).toMatchObject({
      state: 'failed',
      error: 'engine crashed 2 times in a row',
    });
  });

  it('forgets crashes outside the restart window', () => {
    const { manager, child } = setup({ maxRestarts: 1 });
    manager.start();
    child(0).emit('exit', 1);
    vi.advanceTimersByTime(61_000);
    child(1).emit('exit', 1);
    expect(manager.getStatus().state).toBe('restarting');
  });

  it('does not restart after a fatal setup error', () => {
    const { manager, child } = setup();
    manager.start();
    child(0).emit('message', { type: 'fatal', message: 'native engine not found' });
    child(0).emit('exit', 78);
    expect(manager.getStatus()).toMatchObject({
      state: 'failed',
      error: 'native engine not found',
    });

    manager.start();
    child(1).emit('exit', 78);
    expect(manager.getStatus()).toMatchObject({ state: 'failed', error: 'exit code 78' });
  });

  it('ignores messages and exits of replaced processes', () => {
    const { manager, child } = setup();
    manager.start();
    manager.start();
    child(0).emit('message', { type: 'ready', info: INFO });
    child(0).emit('exit', 1);
    expect(manager.getStatus()).toMatchObject({ state: 'starting', generation: 2 });
  });

  it('stops for good, also during a pending restart', () => {
    const { manager, child } = setup();
    manager.start();
    child(0).emit('exit', 1);
    manager.stop();
    vi.advanceTimersByTime(100);
    expect(electron.utilityProcess.fork).toHaveBeenCalledTimes(1);
    expect(manager.getStatus().state).toBe('stopped');

    manager.start();
    manager.stop();
    expect(child(1).kill).toHaveBeenCalled();
    child(1).emit('exit', 0);
    expect(manager.getStatus().state).toBe('stopped');
    manager.stop();
  });

  it('crashes the engine on request (test hook)', () => {
    const { manager, child } = setup();
    manager.crashForTest();
    manager.start();
    manager.crashForTest();
    expect(child(0).postMessage).toHaveBeenCalledWith({ type: 'test-crash' });
  });
});
