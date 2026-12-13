// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';

import { fakeTarget, FakePort } from '../../../test/fake-renderer';
import { EngineClient, EngineError } from './engine-client';

describe('EngineClient', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('attaches ports from the preload script and stops listening', () => {
    const window = fakeTarget();
    const client = new EngineClient(window.target);
    const stop = client.listen();
    const connected = vi.fn();
    const unsubscribe = client.onConnect(connected);

    window.post({ type: 'other' }, [new FakePort()]);
    window.post({ type: 'stackwerk:engine-port' });
    window.post(null);
    expect(client.connected).toBe(false);

    window.deliverPort(new FakePort());
    expect(client.connected).toBe(true);
    expect(connected).toHaveBeenCalledTimes(1);

    unsubscribe();
    window.deliverPort(new FakePort());
    expect(connected).toHaveBeenCalledTimes(1);
    stop();
    expect(window.handlerCount()).toBe(0);
  });

  it('resolves results and rejects engine errors', async () => {
    const client = new EngineClient(fakeTarget().target);
    const port = new FakePort((request) =>
      request.method === 'bad'
        ? { id: request.id, error: { code: 'methodNotFound', message: 'unknown method "bad"' } }
        : { id: request.id, result: request.params },
    );
    client.attach(port as unknown as MessagePort);
    await expect(client.request('echo', 42)).resolves.toBe(42);
    const failure = client.request('bad');
    await expect(failure).rejects.toBeInstanceOf(EngineError);
    await expect(failure).rejects.toMatchObject({ code: 'methodNotFound', name: 'EngineError' });
    expect(port.sent.map((message) => message.id)).toEqual([1, 2]);
  });

  it('ignores noise and replies nobody waits for', async () => {
    const client = new EngineClient(fakeTarget().target);
    const port = new FakePort(() => undefined);
    client.attach(port as unknown as MessagePort);
    const pending = client.request('slow');
    port.receive('noise');
    port.receive({ id: 99, result: 'stray' });
    port.receive({ id: 1, result: 'done' });
    await expect(pending).resolves.toBe('done');
  });

  it('fails without a connection, after a timeout and on disconnect', async () => {
    vi.useFakeTimers();
    const client = new EngineClient(fakeTarget().target, 100);
    await expect(client.request('x')).rejects.toMatchObject({ code: 'disconnected' });

    const port = new FakePort(() => undefined);
    client.attach(port as unknown as MessagePort);
    const slow = client.request('engine.ping');
    vi.advanceTimersByTime(100);
    await expect(slow).rejects.toMatchObject({ code: 'timeout' });

    const waiting = client.request('engine.ping');
    client.attach(new FakePort() as unknown as MessagePort);
    await expect(waiting).rejects.toMatchObject({ code: 'disconnected' });
    expect(port.closed).toBe(true);
    client.disconnect();
    expect(client.connected).toBe(false);
  });

  it('runs jobs with progress, results, errors and cancellation', async () => {
    const client = new EngineClient(fakeTarget().target);
    const port = new FakePort(() => undefined);
    client.attach(port as unknown as MessagePort);
    const progress = vi.fn();
    const job = client.startJob('stack.import', { paths: ['a'] }, progress);
    expect(port.sent).toEqual([
      { type: 'job.start', job: 1, method: 'stack.import', params: { paths: ['a'] } },
    ]);
    port.receive({
      type: 'job.event',
      job: 1,
      event: { type: 'progress', stage: 'import', done: 1, total: 2 },
    });
    expect(progress).toHaveBeenCalledWith({ type: 'progress', stage: 'import', done: 1, total: 2 });
    port.receive({ type: 'job.event', job: 99, event: { type: 'result', result: 0 } });
    port.receive({ type: 'job.event', job: 1, event: { type: 'result', result: { frames: [] } } });
    await expect(job.result).resolves.toEqual({ frames: [] });

    const failing = client.startJob('stack.render', {});
    failing.cancel();
    expect(port.sent.at(-1)).toEqual({ type: 'job.cancel', job: 2 });
    port.receive({
      type: 'job.event',
      job: 2,
      event: { type: 'progress', stage: 'align', done: 1, total: 3 },
    });
    port.receive({
      type: 'job.event',
      job: 2,
      event: { type: 'error', error: { code: 'cancelled', message: 'cancelled' } },
    });
    await expect(failing.result).rejects.toMatchObject({ code: 'cancelled' });

    const lost = client.startJob('stack.render', {});
    client.disconnect();
    await expect(lost.result).rejects.toMatchObject({ code: 'disconnected' });
    lost.cancel();
    const offline = client.startJob('stack.render', {});
    await expect(offline.result).rejects.toMatchObject({ code: 'disconnected' });
    offline.cancel();
  });
});
