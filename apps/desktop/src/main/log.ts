import { appendFileSync, existsSync, mkdirSync, renameSync, statSync } from 'node:fs';
import { join } from 'node:path';

import type { LogLevel } from '@shared/api';

/** The log file is renamed to `stackwerk.old.log` when it grows beyond this. */
export const MAX_LOG_BYTES = 1024 * 1024;

/** A plain-text log in `directory` (one line per entry, newest last). */
export class Log {
  readonly file: string;

  constructor(
    private readonly directory: string,
    private readonly now: () => Date = () => new Date(),
  ) {
    this.file = join(directory, 'stackwerk.log');
  }

  write(level: LogLevel, message: string): void {
    try {
      mkdirSync(this.directory, { recursive: true });
      if (existsSync(this.file) && statSync(this.file).size > MAX_LOG_BYTES) {
        renameSync(this.file, join(this.directory, 'stackwerk.old.log'));
      }
      const text = message.replace(/\s+/g, ' ').slice(0, 2000);
      appendFileSync(this.file, `${this.now().toISOString()} ${level.toUpperCase()} ${text}\n`);
    } catch {
      // Logging must never break the app.
    }
  }
}
