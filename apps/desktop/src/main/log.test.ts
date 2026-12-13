import { mkdtempSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { Log, MAX_LOG_BYTES } from './log';

describe('Log', () => {
  it('appends lines and rotates large files', () => {
    const directory = join(mkdtempSync(join(tmpdir(), 'stackwerk-log-')), 'logs');
    const log = new Log(directory, () => new Date('2026-12-13T10:00:00Z'));
    log.write('info', 'hello\nworld');
    log.write('error', 'x'.repeat(3000));
    const lines = readFileSync(log.file, 'utf8').trim().split('\n');
    expect(lines[0]).toBe('2026-12-13T10:00:00.000Z INFO hello world');
    expect(lines[1]).toHaveLength('2026-12-13T10:00:00.000Z ERROR '.length + 2000);
    writeFileSync(log.file, 'y'.repeat(MAX_LOG_BYTES + 1));
    log.write('warn', 'after rotation');
    expect(existsSync(join(directory, 'stackwerk.old.log'))).toBe(true);
    expect(readFileSync(log.file, 'utf8')).toContain('WARN after rotation');
  });

  it('never throws and knows its levels', () => {
    const log = new Log('\0invalid');
    expect(() => {
      log.write('info', 'x');
    }).not.toThrow();
    const directory = mkdtempSync(join(tmpdir(), 'stackwerk-log-'));
    const plain = new Log(directory);
    plain.write('info', 'with the real clock');
    expect(readFileSync(plain.file, 'utf8')).toMatch(
      /^\d{4}-\d{2}-\d{2}T.* INFO with the real clock/,
    );
  });
});
