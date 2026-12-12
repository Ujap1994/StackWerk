import { describe, expect, it, vi } from 'vitest';

import type { HostToMainMessage, MainToHostMessage } from '@shared/engine';

import { handleRequest, startHost, type HostMessagePort, type NativeEngine } from './host';

const INFO = { name: 'E', version: '1', os: 'linux', arch: 'x86_64', threads: 2, debug: false };

function fakeEngine(dispatch: (request: string) => string = () => '{"result":1}'): NativeEngine {
  return { dispatch: vi.fn(dispatch) };
}

function infoEngine(): NativeEngine {
  return fakeEngine((request) =>
    request.includes('engine.info') ? JSON.stringify({ result: INFO }) : '{"result":"pong"}',
  );
}

describe('handleRequest', () => {
  it('passes requests to the engine and adds the id', () => {
    const dispatch = vi.fn(() => '{"result":1}');
    const engine = { dispatch };
    expect(handleRequest(engine, { id: 7, method: 'engine.ping', params: { a: 1 } })).toEqual({
      id: 7,
      result: 1,
    });
    expect(dispatch).toHaveBeenCalledWith('{"method":"engine.ping","params":{"a":1}}');
    handleRequest(engine, { id: 8, method: 'engine.info' });
    expect(dispatch).toHaveBeenLastCalledWith('{"method":"engine.info","params":null}');
  });

  it('ignores messages that are not requests', () => {
    expect(handleRequest(fakeEngine(), { hello: true })).toBeNull();
  });

  it('turns engine failures into error replies', () => {
    const throwing = fakeEngine(() => {
      throw new Error('boom');
    });
    expect(handleRequest(throwing, { id: 1, method: 'x' })).toEqual({
      id: 1,
      error: { code: 'hostError', message: 'boom' },
    });
    const garbage = fakeEngine(() => 'not json');
    expect(handleRequest(garbage, { id: 2, method: 'x' })).toMatchObject({
      id: 2,
      error: { code: 'hostError' },
    });
  });
});

function fakeParent() {
  const sent: HostToMainMessage[] = [];
  let listener: ((event: { data: MainToHostMessage; ports: HostMessagePort[] }) => void) | null =
    null;
  return {
    sent,
    port: {
      postMessage: (message: HostToMainMessage) => sent.push(message),
      on: (_event: 'message', handler: NonNullable<typeof listener>) => {
        listener = handler;
      },
    },
    deliver: (data: MainToHostMessage, ports: HostMessagePort[] = []) => {
      listener?.({ data, ports });
    },
  };
}

function fakePort() {
  let handler: ((event: { data: unknown }) => void) | null = null;
  return {
    postMessage: vi.fn(),
    start: vi.fn(),
    on: (_event: 'message', listener: (event: { data: unknown }) => void) => {
      handler = listener;
    },
    receive: (data: unknown) => {
      handler?.({ data });
    },
  };
}

describe('startHost', () => {
  it('reports ready and serves connected ports', () => {
    const parent = fakeParent();
    const exit = vi.fn();
    startHost(parent.port, infoEngine, exit);
    expect(parent.sent).toEqual([{ type: 'ready', info: INFO }]);

    const port = fakePort();
    parent.deliver({ type: 'connect' }, [port]);
    expect(port.start).toHaveBeenCalled();
    port.receive({ id: 3, method: 'engine.ping' });
    expect(port.postMessage).toHaveBeenCalledWith({ id: 3, result: 'pong' });
    port.receive('noise');
    expect(port.postMessage).toHaveBeenCalledTimes(1);

    parent.deliver({ type: 'connect' });
    expect(exit).not.toHaveBeenCalled();
  });

  it('exits on the crash test hook', () => {
    const parent = fakeParent();
    const exit = vi.fn();
    startHost(parent.port, infoEngine, exit);
    parent.deliver({ type: 'test-crash' });
    expect(exit).toHaveBeenCalledWith(70);
  });

  it('reports a fatal error when the engine cannot be loaded', () => {
    const parent = fakeParent();
    const exit = vi.fn();
    startHost(
      parent.port,
      () => {
        throw new Error('native engine not found');
      },
      exit,
    );
    expect(parent.sent).toEqual([{ type: 'fatal', message: 'native engine not found' }]);
    expect(exit).toHaveBeenCalledWith(78);
  });

  it('reports a fatal error when the engine gives no valid info', () => {
    const parent = fakeParent();
    const exit = vi.fn();
    startHost(parent.port, () => fakeEngine(() => '{"result":{}}'), exit);
    expect(parent.sent).toEqual([
      { type: 'fatal', message: 'the native engine returned no valid engine.info' },
    ]);
    startHost(
      parent.port,
      () =>
        fakeEngine(() => {
          // eslint-disable-next-line @typescript-eslint/only-throw-error -- native code may throw anything
          throw 'plain string';
        }),
      exit,
    );
    expect(parent.sent[1]).toEqual({ type: 'fatal', message: 'plain string' });
  });
});
