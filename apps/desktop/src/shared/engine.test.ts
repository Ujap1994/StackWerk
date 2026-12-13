import { describe, expect, it } from 'vitest';

import {
  isEngineInfo,
  isEngineReply,
  isEngineRequest,
  isJobCancelMessage,
  isJobEventMessage,
  isJobStartMessage,
} from './engine';

const info = { name: 'E', version: '1', os: 'linux', arch: 'x86_64', threads: 4, debug: false };

describe('engine message guards', () => {
  it('recognizes requests', () => {
    expect(isEngineRequest({ id: 1, method: 'engine.info' })).toBe(true);
    expect(isEngineRequest({ id: '1', method: 'engine.info' })).toBe(false);
    expect(isEngineRequest({ id: 1, method: 2 })).toBe(false);
    expect(isEngineRequest(null)).toBe(false);
    expect(isEngineRequest('x')).toBe(false);
  });

  it('recognizes replies', () => {
    expect(isEngineReply({ id: 1, result: null })).toBe(true);
    expect(isEngineReply({ id: 1, error: { code: 'timeout', message: '' } })).toBe(true);
    expect(isEngineReply({ id: 1 })).toBe(false);
    expect(isEngineReply({ result: 1 })).toBe(false);
    expect(isEngineReply(undefined)).toBe(false);
  });

  it('recognizes engine info', () => {
    expect(isEngineInfo(info)).toBe(true);
    for (const key of Object.keys(info)) {
      expect(isEngineInfo({ ...info, [key]: Symbol.iterator })).toBe(false);
    }
    expect(isEngineInfo(null)).toBe(false);
  });

  it('recognizes job messages', () => {
    expect(isJobStartMessage({ type: 'job.start', job: 1, method: 'x' })).toBe(true);
    expect(isJobStartMessage({ type: 'job.start', job: 1 })).toBe(false);
    expect(isJobStartMessage({ type: 'job.start', method: 'x' })).toBe(false);
    expect(isJobStartMessage({ type: 'other', job: 1, method: 'x' })).toBe(false);
    expect(isJobStartMessage(null)).toBe(false);
    expect(isJobCancelMessage({ type: 'job.cancel', job: 1 })).toBe(true);
    expect(isJobCancelMessage({ type: 'job.cancel' })).toBe(false);
    expect(isJobCancelMessage({ type: 'x', job: 1 })).toBe(false);
    expect(isJobCancelMessage(3)).toBe(false);
    expect(isJobEventMessage({ type: 'job.event', job: 1, event: { type: 'result' } })).toBe(true);
    expect(isJobEventMessage({ type: 'job.event', job: 1, event: 1 })).toBe(false);
    expect(isJobEventMessage({ type: 'job.event', event: {} })).toBe(false);
    expect(isJobEventMessage({ type: 'x', job: 1, event: {} })).toBe(false);
    expect(isJobEventMessage(undefined)).toBe(false);
  });
});
