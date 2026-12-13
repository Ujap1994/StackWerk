/**
 * Types shared by the main process, the engine host and the renderer for
 * talking to the Rust engine.
 */

/** Information reported by the `engine.info` method. */
export interface EngineInfo {
  readonly name: string;
  readonly version: string;
  readonly os: string;
  readonly arch: string;
  readonly threads: number;
  readonly debug: boolean;
}

export type EngineState = 'starting' | 'running' | 'restarting' | 'failed' | 'stopped';

/** Engine process status, broadcast by the main process. */
export interface EngineStatus {
  readonly state: EngineState;
  /** Increases every time a new engine process starts. */
  readonly generation: number;
  /** Number of automatic restarts after a crash. */
  readonly restarts: number;
  readonly info: EngineInfo | null;
  readonly error: string | null;
}

/** A request sent over the engine MessagePort. */
export interface EngineRequest {
  readonly id: number;
  readonly method: string;
  readonly params?: unknown;
}

/**
 * Error codes: those of the engine API (crates/stackwerk-core/src/engine.rs)
 * plus problems outside the engine (host and transport).
 */
export type EngineErrorCode =
  | 'invalidRequest'
  | 'methodNotFound'
  | 'hostError'
  | 'disconnected'
  | 'timeout'
  | 'cancelled'
  | 'failed';

export interface EngineErrorBody {
  readonly code: EngineErrorCode;
  readonly message: string;
}

/** A reply sent over the engine MessagePort. */
export type EngineReply =
  | { readonly id: number; readonly result: unknown }
  | { readonly id: number; readonly error: EngineErrorBody };

/** Messages from the engine host to the main process. */
export type HostToMainMessage =
  | { readonly type: 'ready'; readonly info: EngineInfo }
  | { readonly type: 'fatal'; readonly message: string };

/** Messages from the main process to the engine host. */
export type MainToHostMessage = { readonly type: 'connect' } | { readonly type: 'test-crash' };

/** Exit code the host uses for unrecoverable setup errors (no restart). */
export const HOST_EXIT_FATAL = 78;

/** Exit code of a deliberate crash (test hook). */
export const HOST_EXIT_TEST_CRASH = 70;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

export function isEngineRequest(value: unknown): value is EngineRequest {
  return isRecord(value) && typeof value['id'] === 'number' && typeof value['method'] === 'string';
}

export function isEngineReply(value: unknown): value is EngineReply {
  return (
    isRecord(value) && typeof value['id'] === 'number' && ('result' in value || 'error' in value)
  );
}

export function isEngineInfo(value: unknown): value is EngineInfo {
  return (
    isRecord(value) &&
    typeof value['name'] === 'string' &&
    typeof value['version'] === 'string' &&
    typeof value['os'] === 'string' &&
    typeof value['arch'] === 'string' &&
    typeof value['threads'] === 'number' &&
    typeof value['debug'] === 'boolean'
  );
}

/** The steps of a job that report progress (crates/stackwerk-pipeline). */
export type JobStage = 'import' | 'order' | 'align' | 'fuse' | 'compose';

/** An event of a long-running job. */
export type JobEvent =
  | {
      readonly type: 'progress';
      readonly stage: JobStage;
      readonly done: number;
      readonly total: number;
    }
  | { readonly type: 'result'; readonly result: unknown }
  | { readonly type: 'error'; readonly error: EngineErrorBody };

/** Window → engine host: start a job. */
export interface JobStartMessage {
  readonly type: 'job.start';
  readonly job: number;
  readonly method: string;
  readonly params?: unknown;
}

/** Window → engine host: cancel a job. */
export interface JobCancelMessage {
  readonly type: 'job.cancel';
  readonly job: number;
}

/** Engine host → window: an event of a job. */
export interface JobEventMessage {
  readonly type: 'job.event';
  readonly job: number;
  readonly event: JobEvent;
}

export function isJobStartMessage(value: unknown): value is JobStartMessage {
  return (
    isRecord(value) &&
    value['type'] === 'job.start' &&
    typeof value['job'] === 'number' &&
    typeof value['method'] === 'string'
  );
}

export function isJobCancelMessage(value: unknown): value is JobCancelMessage {
  return isRecord(value) && value['type'] === 'job.cancel' && typeof value['job'] === 'number';
}

export function isJobEventMessage(value: unknown): value is JobEventMessage {
  return (
    isRecord(value) &&
    value['type'] === 'job.event' &&
    typeof value['job'] === 'number' &&
    isRecord(value['event'])
  );
}
