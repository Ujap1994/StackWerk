import { afterEach, describe, expect, it, vi } from 'vitest';

import { JobRunner, type NativeJobs, type Timer } from './jobs';

function fakeEngine(replies: string[]) {
  let next = 10;
  const jobStart = vi.fn(() => next++);
  const jobPoll = vi.fn(() => replies.shift() ?? '{"events":[],"done":true}');
  const jobCancel = vi.fn(() => true);
  const engine: NativeJobs = { jobStart, jobPoll, jobCancel };
  return { engine, jobStart, jobPoll, jobCancel };
}

function fakeTimer() {
  let callback: (() => void) | null = null;
  const start = vi.fn((cb: () => void) => {
    callback = cb;
    return 'handle';
  });
  const stop = vi.fn(() => {
    callback = null;
  });
  const timer: Timer = { setInterval: start, clearInterval: stop };
  return {
    timer,
    start,
    stop,
    tick: () => {
      callback?.();
    },
    running: () => callback !== null,
  };
}

describe('JobRunner', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('starts jobs, forwards their events and stops polling when all are done', () => {
    const fake = fakeEngine([
      '{"events":[{"type":"progress","stage":"import","done":1,"total":2}],"done":false}',
      '{"events":[{"type":"result","result":{"frames":[]}}],"done":true}',
    ]);
    const clock = fakeTimer();
    const post = vi.fn();
    const runner = new JobRunner(fake.engine, post, {}, clock.timer, 50);
    expect(
      runner.handle({ type: 'job.start', job: 1, method: 'stack.import', params: { a: 1 } }),
    ).toBe(true);
    expect(fake.jobStart).toHaveBeenCalledWith('{"method":"stack.import","params":{"a":1}}');
    expect(clock.start).toHaveBeenCalledWith(expect.any(Function), 50);
    clock.tick();
    expect(post).toHaveBeenLastCalledWith({
      type: 'job.event',
      job: 1,
      event: { type: 'progress', stage: 'import', done: 1, total: 2 },
    });
    clock.tick();
    expect(post).toHaveBeenLastCalledWith({
      type: 'job.event',
      job: 1,
      event: { type: 'result', result: { frames: [] } },
    });
    expect(clock.running()).toBe(false);
    // Polling again without jobs does nothing.
    runner.poll();
    expect(clock.stop).toHaveBeenCalledTimes(1);
  });

  it('shares one timer, cancels jobs and ignores other messages', () => {
    const fake = fakeEngine(['{"events":[],"done":false}', '{"events":[],"done":false}']);
    const clock = fakeTimer();
    const runner = new JobRunner(fake.engine, vi.fn(), {}, clock.timer);
    runner.handle({ type: 'job.start', job: 1, method: 'a' });
    runner.handle({ type: 'job.start', job: 2, method: 'b' });
    expect(clock.start).toHaveBeenCalledTimes(1);
    expect(fake.jobStart).toHaveBeenLastCalledWith('{"method":"b","params":{}}');
    expect(runner.handle({ type: 'job.cancel', job: 2 })).toBe(true);
    expect(fake.jobCancel).toHaveBeenCalledWith(11);
    expect(runner.handle({ type: 'job.cancel', job: 99 })).toBe(true);
    expect(fake.jobCancel).toHaveBeenCalledTimes(1);
    expect(runner.handle({ id: 1, method: 'engine.ping' })).toBe(false);
    runner.dispose();
    expect(fake.jobCancel).toHaveBeenCalledTimes(3);
    expect(clock.running()).toBe(false);
  });

  it('adds default parameters that a job does not set', () => {
    const fake = fakeEngine([]);
    const runner = new JobRunner(fake.engine, vi.fn(), { memoryBudget: 7 }, fakeTimer().timer);
    runner.handle({ type: 'job.start', job: 1, method: 'a', params: { x: 1 } });
    expect(fake.jobStart).toHaveBeenLastCalledWith(
      '{"method":"a","params":{"memoryBudget":7,"x":1}}',
    );
    runner.handle({ type: 'job.start', job: 2, method: 'b', params: { memoryBudget: 3 } });
    expect(fake.jobStart).toHaveBeenLastCalledWith('{"method":"b","params":{"memoryBudget":3}}');
    runner.handle({ type: 'job.start', job: 3, method: 'c', params: null });
    expect(fake.jobStart).toHaveBeenLastCalledWith('{"method":"c","params":{"memoryBudget":7}}');
    runner.handle({ type: 'job.start', job: 4, method: 'd', params: [1] });
    expect(fake.jobStart).toHaveBeenLastCalledWith('{"method":"d","params":[1]}');
    runner.handle({ type: 'job.start', job: 5, method: 'e', params: 2 });
    expect(fake.jobStart).toHaveBeenLastCalledWith('{"method":"e","params":2}');
  });

  it('uses the system timer by default', () => {
    vi.useFakeTimers();
    const fake = fakeEngine(['{"events":[{"type":"result","result":1}],"done":true}']);
    const post = vi.fn();
    const runner = new JobRunner(fake.engine, post);
    runner.handle({ type: 'job.start', job: 3, method: 'x' });
    vi.advanceTimersByTime(100);
    expect(post).toHaveBeenCalledWith({
      type: 'job.event',
      job: 3,
      event: { type: 'result', result: 1 },
    });
    vi.advanceTimersByTime(500);
    expect(fake.jobPoll).toHaveBeenCalledTimes(1);
  });
});
