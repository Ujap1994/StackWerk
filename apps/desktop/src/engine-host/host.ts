import {
  HOST_EXIT_FATAL,
  HOST_EXIT_TEST_CRASH,
  isEngineInfo,
  isEngineRequest,
  type EngineInfo,
  type EngineReply,
  type HostToMainMessage,
  type MainToHostMessage,
} from '@shared/engine';

import { JobRunner, type NativeJobs } from './jobs';

/** The functions of the native addon (crates/stackwerk-node). */
export interface NativeEngine extends NativeJobs {
  dispatch(request: string): string;
}

/** The part of Electron's MessagePortMain the host uses. */
export interface HostMessagePort {
  postMessage(message: unknown): void;
  on(event: 'message', listener: (event: { data: unknown }) => void): void;
  on(event: 'close', listener: () => void): void;
  start(): void;
}

/** The part of `process.parentPort` the host uses. */
export interface HostParentPort {
  postMessage(message: HostToMainMessage): void;
  on(
    event: 'message',
    listener: (event: { data: MainToHostMessage; ports: HostMessagePort[] }) => void,
  ): void;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/**
 * Answers one message from a window. Returns `null` for messages that are not
 * requests (they are ignored).
 */
export function handleRequest(
  engine: Pick<NativeEngine, 'dispatch'>,
  data: unknown,
): EngineReply | null {
  if (!isEngineRequest(data)) {
    return null;
  }
  try {
    const reply = JSON.parse(
      engine.dispatch(JSON.stringify({ method: data.method, params: data.params ?? null })),
    ) as { result: unknown } | { error: { code: 'invalidRequest'; message: string } };
    return { id: data.id, ...reply };
  } catch (error) {
    return { id: data.id, error: { code: 'hostError', message: errorMessage(error) } };
  }
}

/** Loads the engine and asks it who it is; throws on any problem. */
function engineInfo(engine: NativeEngine): EngineInfo {
  const reply = JSON.parse(engine.dispatch('{"method":"engine.info"}')) as { result?: unknown };
  if (!isEngineInfo(reply.result)) {
    throw new Error('the native engine returned no valid engine.info');
  }
  return reply.result;
}

/**
 * Starts the host: loads the engine, reports `ready` (or `fatal`) to the main
 * process and serves every port the main process sends. Every job gets
 * `jobDefaults` for the parameters it does not set.
 */
export function startHost(
  parentPort: HostParentPort,
  loadEngine: () => NativeEngine,
  exit: (code: number) => void,
  jobDefaults: Readonly<Record<string, unknown>> = {},
): void {
  let engine: NativeEngine;
  let info: EngineInfo;
  try {
    engine = loadEngine();
    info = engineInfo(engine);
  } catch (error) {
    parentPort.postMessage({ type: 'fatal', message: errorMessage(error) });
    exit(HOST_EXIT_FATAL);
    return;
  }

  parentPort.on('message', (event) => {
    if (event.data.type === 'test-crash') {
      exit(HOST_EXIT_TEST_CRASH);
      return;
    }
    // The only other message is `connect`, which carries the new port.
    const [port] = event.ports;
    if (port === undefined) {
      return;
    }
    const jobs = new JobRunner(
      engine,
      (message) => {
        port.postMessage(message);
      },
      jobDefaults,
    );
    port.on('close', () => {
      jobs.dispose();
    });
    port.on('message', (message) => {
      if (jobs.handle(message.data)) {
        return;
      }
      const reply = handleRequest(engine, message.data);
      if (reply !== null) {
        port.postMessage(reply);
      }
    });
    port.start();
  });

  parentPort.postMessage({ type: 'ready', info });
}
