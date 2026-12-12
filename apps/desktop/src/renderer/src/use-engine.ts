import { useCallback, useEffect, useRef, useState } from 'react';

import type { StackWerkApi } from '@shared/api';
import { isEngineInfo, type EngineInfo, type EngineStatus } from '@shared/engine';

import type { EngineClient } from './engine-client';

/** What the UI shows about the engine. */
export type ConnectionState =
  'starting' | 'connecting' | 'ready' | 'restarting' | 'failed' | 'stopped';

export interface EngineView {
  readonly state: ConnectionState;
  readonly status: EngineStatus | null;
  /** Engine info fetched through the UI's own connection (the round trip). */
  readonly info: EngineInfo | null;
  /** Duration of the last `engine.ping` round trip in milliseconds. */
  readonly roundTripMs: number | null;
  /** Measures the round trip again. */
  readonly ping: () => Promise<void>;
}

/** What the UI learned over the connection to one engine process. */
interface Connection {
  readonly generation: number;
  readonly info: EngineInfo | null;
  readonly roundTripMs: number | null;
}

export function connectionState(
  status: EngineStatus | null,
  info: EngineInfo | null,
): ConnectionState {
  if (status === null) {
    return 'starting';
  }
  if (status.state === 'running') {
    return info === null ? 'connecting' : 'ready';
  }
  return status.state;
}

function defaultNow(): number {
  return performance.now();
}

/**
 * Follows the engine process status, connects to every new engine process
 * and fetches its info through the UI's own MessagePort.
 */
export function useEngine(
  api: StackWerkApi,
  client: EngineClient,
  now: () => number = defaultNow,
): EngineView {
  const [status, setStatus] = useState<EngineStatus | null>(null);
  const [connection, setConnection] = useState<Connection | null>(null);
  /** The engine generation the last port was requested for. */
  const generationRef = useRef(0);

  const ping = useCallback(async () => {
    const generation = generationRef.current;
    const started = now();
    let roundTripMs: number | null = null;
    try {
      await client.request('engine.ping', { sent: Date.now() });
      roundTripMs = Math.round((now() - started) * 10) / 10;
    } catch {
      // Not connected (any more): no measurement.
    }
    setConnection((current) =>
      current?.generation === generation ? { ...current, roundTripMs } : current,
    );
  }, [client, now]);

  useEffect(() => {
    const stopListening = client.listen();
    const stopConnect = client.onConnect(() => {
      const generation = generationRef.current;
      client.request('engine.info').then(
        (value) => {
          setConnection({
            generation,
            info: isEngineInfo(value) ? value : null,
            roundTripMs: null,
          });
          void ping();
        },
        () => {
          setConnection(null);
        },
      );
    });
    const stopStatus = api.engine.onStatus(setStatus);
    void api.engine.status().then(setStatus);
    return () => {
      stopListening();
      stopConnect();
      stopStatus();
      client.disconnect();
    };
  }, [api, client, ping]);

  useEffect(() => {
    if (status?.state === 'running') {
      if (generationRef.current !== status.generation) {
        generationRef.current = status.generation;
        api.engine.requestPort();
      }
    } else if (status !== null) {
      client.disconnect();
    }
  }, [api, client, status]);

  const current =
    status?.state === 'running' && connection?.generation === status.generation ? connection : null;
  const info = current?.info ?? null;
  return {
    state: connectionState(status, info),
    status,
    info,
    roundTripMs: current?.roundTripMs ?? null,
    ping,
  };
}
