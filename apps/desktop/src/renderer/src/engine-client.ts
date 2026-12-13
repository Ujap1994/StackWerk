import { ENGINE_PORT_MESSAGE, type Unsubscribe } from '@shared/api';
import {
  isEngineReply,
  isJobEventMessage,
  type EngineErrorCode,
  type JobEvent,
  type JobEventMessage,
} from '@shared/engine';

/** An error reply of the engine, or a transport problem. */
export class EngineError extends Error {
  constructor(
    readonly code: EngineErrorCode,
    message: string,
  ) {
    super(message);
    this.name = 'EngineError';
  }
}

interface Pending {
  readonly resolve: (value: unknown) => void;
  readonly reject: (error: EngineError) => void;
  readonly timer: ReturnType<typeof setTimeout>;
}

/** A progress report of a job. */
export type JobProgress = Extract<JobEvent, { type: 'progress' }>;

/** A running job: its result, and a way to cancel it. */
export interface EngineJob {
  readonly result: Promise<unknown>;
  cancel(): void;
}

interface RunningJob {
  readonly resolve: (value: unknown) => void;
  readonly reject: (error: EngineError) => void;
  readonly onProgress: ((progress: JobProgress) => void) | undefined;
}

/** The window events the client listens to. */
export type MessageTarget = Pick<Window, 'addEventListener' | 'removeEventListener'>;

/**
 * Talks to the engine over the MessagePort the preload script hands to the
 * page. A new port (after an engine restart) replaces the old one; requests
 * still waiting on the old port fail with `disconnected`.
 */
export class EngineClient {
  private port: MessagePort | null = null;
  private nextId = 1;
  private readonly pending = new Map<number, Pending>();
  private readonly jobs = new Map<number, RunningJob>();
  private nextJob = 1;
  private readonly connectListeners = new Set<() => void>();

  constructor(
    private readonly target: MessageTarget,
    private readonly timeoutMs = 10_000,
  ) {}

  /** Starts listening for ports from the preload script. */
  listen(): Unsubscribe {
    const handler = (event: MessageEvent): void => {
      const data = event.data as { type?: unknown } | null;
      const [port] = event.ports;
      if (data?.type === ENGINE_PORT_MESSAGE && port !== undefined) {
        this.attach(port);
      }
    };
    this.target.addEventListener('message', handler);
    return () => {
      this.target.removeEventListener('message', handler);
    };
  }

  get connected(): boolean {
    return this.port !== null;
  }

  /** Calls `listener` whenever a new port is attached. */
  onConnect(listener: () => void): Unsubscribe {
    this.connectListeners.add(listener);
    return () => {
      this.connectListeners.delete(listener);
    };
  }

  attach(port: MessagePort): void {
    this.disconnect();
    this.port = port;
    port.onmessage = (event: MessageEvent) => {
      this.receive(event.data);
    };
    for (const listener of this.connectListeners) {
      listener();
    }
  }

  /** Closes the port; waiting requests fail with `disconnected`. */
  disconnect(): void {
    this.port?.close();
    this.port = null;
    for (const [id, waiting] of this.pending) {
      clearTimeout(waiting.timer);
      this.pending.delete(id);
      waiting.reject(new EngineError('disconnected', 'the engine connection was closed'));
    }
    for (const [job, running] of this.jobs) {
      this.jobs.delete(job);
      running.reject(new EngineError('disconnected', 'the engine connection was closed'));
    }
  }

  /**
   * Starts a long-running job (import, render, export). Progress goes to
   * `onProgress`; the result settles when the job ends. Jobs have no timeout.
   */
  startJob(
    method: string,
    params: unknown,
    onProgress?: (progress: JobProgress) => void,
  ): EngineJob {
    const port = this.port;
    if (port === null) {
      return {
        result: Promise.reject(new EngineError('disconnected', 'the engine is not connected')),
        cancel: () => undefined,
      };
    }
    const job = this.nextJob++;
    const result = new Promise((resolve, reject: (error: EngineError) => void) => {
      this.jobs.set(job, { resolve, reject, onProgress });
    });
    port.postMessage({ type: 'job.start', job, method, params });
    return {
      result,
      cancel: () => {
        this.port?.postMessage({ type: 'job.cancel', job });
      },
    };
  }

  private receiveJob(message: JobEventMessage): void {
    const running = this.jobs.get(message.job);
    if (running === undefined) {
      return;
    }
    const event = message.event;
    if (event.type === 'progress') {
      running.onProgress?.(event);
      return;
    }
    this.jobs.delete(message.job);
    if (event.type === 'result') {
      running.resolve(event.result);
    } else {
      running.reject(new EngineError(event.error.code, event.error.message));
    }
  }

  request(method: string, params?: unknown): Promise<unknown> {
    const port = this.port;
    if (port === null) {
      return Promise.reject(new EngineError('disconnected', 'the engine is not connected'));
    }
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new EngineError('timeout', `${method} took longer than ${this.timeoutMs} ms`));
      }, this.timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      port.postMessage({ id, method, params });
    });
  }

  private receive(data: unknown): void {
    if (isJobEventMessage(data)) {
      this.receiveJob(data);
      return;
    }
    if (!isEngineReply(data)) {
      return;
    }
    const waiting = this.pending.get(data.id);
    if (waiting === undefined) {
      return;
    }
    clearTimeout(waiting.timer);
    this.pending.delete(data.id);
    if ('result' in data) {
      waiting.resolve(data.result);
    } else {
      waiting.reject(new EngineError(data.error.code, data.error.message));
    }
  }
}
