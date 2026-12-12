// @vitest-environment jsdom
import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { ENGINE_INFO, fakeApi, fakeTarget, FakePort, status } from '../../../test/fake-renderer';
import { EngineClient } from './engine-client';
import { connectionState, useEngine } from './use-engine';

function setup(options: Parameters<typeof fakeApi>[0] = {}) {
  const fake = fakeApi(options);
  const window = fakeTarget();
  const client = new EngineClient(window.target);
  let time = 0;
  const now = () => (time += 2.5);
  const hook = renderHook(() => useEngine(fake.api, client, now));
  return { ...fake, window, client, hook };
}

describe('connectionState', () => {
  it('maps process status and connection to what the UI shows', () => {
    expect(connectionState(null, null)).toBe('starting');
    expect(connectionState(status('running'), null)).toBe('connecting');
    expect(connectionState(status('running'), ENGINE_INFO)).toBe('ready');
    expect(connectionState(status('failed'), ENGINE_INFO)).toBe('failed');
  });
});

describe('useEngine', () => {
  it('connects to a running engine and measures the round trip', async () => {
    const { api, window, hook } = setup();
    await waitFor(() => {
      expect(api.engine.requestPort).toHaveBeenCalledTimes(1);
    });
    expect(hook.result.current.state).toBe('connecting');
    act(() => {
      window.deliverPort(new FakePort());
    });
    await waitFor(() => {
      expect(hook.result.current.state).toBe('ready');
    });
    expect(hook.result.current.info).toEqual(ENGINE_INFO);
    await waitFor(() => {
      expect(hook.result.current.roundTripMs).toBe(2.5);
    });
    await act(() => hook.result.current.ping());
    expect(hook.result.current.roundTripMs).toBe(2.5);
  });

  it('reconnects after a restart and drops the old connection', async () => {
    const { api, window, client, hook, setStatus } = setup();
    await waitFor(() => {
      expect(api.engine.requestPort).toHaveBeenCalledTimes(1);
    });
    act(() => {
      window.deliverPort(new FakePort());
    });
    await waitFor(() => {
      expect(hook.result.current.state).toBe('ready');
    });

    act(() => {
      setStatus(status('restarting', 1));
    });
    expect(hook.result.current.state).toBe('restarting');
    expect(hook.result.current.info).toBeNull();
    expect(client.connected).toBe(false);

    act(() => {
      setStatus(status('running', 2));
    });
    expect(api.engine.requestPort).toHaveBeenCalledTimes(2);
    act(() => {
      setStatus(status('running', 2));
    });
    expect(api.engine.requestPort).toHaveBeenCalledTimes(2);
  });

  it('shows no info when the engine answers badly', async () => {
    const { api, window, hook } = setup();
    await waitFor(() => {
      expect(api.engine.requestPort).toHaveBeenCalled();
    });
    act(() => {
      window.deliverPort(new FakePort((request) => ({ id: request.id, result: { bogus: 1 } })));
    });
    await waitFor(() => {
      expect(hook.result.current.roundTripMs).toBe(2.5);
    });
    expect(hook.result.current.state).toBe('connecting');

    act(() => {
      window.deliverPort(
        new FakePort((request) => ({
          id: request.id,
          error: { code: 'hostError', message: 'boom' },
        })),
      );
    });
    await waitFor(() => {
      expect(hook.result.current.roundTripMs).toBeNull();
    });
  });

  it('measures nothing without a connection', async () => {
    const { hook } = setup({ status: status('starting') });
    await waitFor(() => {
      expect(hook.result.current.state).toBe('starting');
    });
    await act(() => hook.result.current.ping());
    expect(hook.result.current.roundTripMs).toBeNull();
  });

  it('cleans up on unmount', async () => {
    const { api, window, hook, listenerCount, client } = setup();
    await waitFor(() => {
      expect(api.engine.status).toHaveBeenCalled();
    });
    act(() => {
      window.deliverPort(new FakePort());
    });
    hook.unmount();
    expect(listenerCount()).toBe(0);
    expect(window.handlerCount()).toBe(0);
    expect(client.connected).toBe(false);
  });
});
