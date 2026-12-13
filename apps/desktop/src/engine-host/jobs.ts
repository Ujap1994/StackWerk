import {
  isJobCancelMessage,
  isJobStartMessage,
  type JobEvent,
  type JobEventMessage,
} from '@shared/engine';

/** The job functions of the native addon (crates/stackwerk-node). */
export interface NativeJobs {
  jobStart(request: string): number;
  jobPoll(id: number): string;
  jobCancel(id: number): boolean;
}

/** Timer functions, replaceable in tests. */
export interface Timer {
  setInterval(callback: () => void, ms: number): unknown;
  clearInterval(handle: unknown): void;
}

const systemTimer: Timer = {
  setInterval: (callback, ms) => setInterval(callback, ms),
  clearInterval: (handle) => {
    clearInterval(handle as ReturnType<typeof setInterval>);
  },
};

/**
 * Runs the jobs of one window: starts them in the engine, polls their events
 * while any job is running and forwards them to the window.
 */
export class JobRunner {
  /** Window job id → engine job id. */
  private readonly active = new Map<number, number>();
  private timerHandle: unknown = null;

  constructor(
    private readonly engine: NativeJobs,
    private readonly post: (message: JobEventMessage) => void,
    private readonly timer: Timer = systemTimer,
    private readonly intervalMs = 100,
  ) {}

  /** Handles a job message; returns false for other messages. */
  handle(message: unknown): boolean {
    if (isJobStartMessage(message)) {
      const request = JSON.stringify({ method: message.method, params: message.params ?? null });
      this.active.set(message.job, this.engine.jobStart(request));
      this.timerHandle ??= this.timer.setInterval(() => {
        this.poll();
      }, this.intervalMs);
      return true;
    }
    if (isJobCancelMessage(message)) {
      const id = this.active.get(message.job);
      if (id !== undefined) {
        this.engine.jobCancel(id);
      }
      return true;
    }
    return false;
  }

  /** Forwards the new events of every running job. */
  poll(): void {
    for (const [job, id] of this.active) {
      const reply = JSON.parse(this.engine.jobPoll(id)) as {
        events: JobEvent[];
        done: boolean;
      };
      for (const event of reply.events) {
        this.post({ type: 'job.event', job, event });
      }
      if (reply.done) {
        this.active.delete(job);
      }
    }
    if (this.active.size === 0 && this.timerHandle !== null) {
      this.timer.clearInterval(this.timerHandle);
      this.timerHandle = null;
    }
  }

  /** Cancels every running job (the window went away). */
  dispose(): void {
    for (const id of this.active.values()) {
      this.engine.jobCancel(id);
    }
    this.active.clear();
    this.poll();
  }
}
