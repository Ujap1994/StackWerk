import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

import { settingsFrom, type Settings, type SettingsPatch } from '@shared/settings';

/** Settings stored as JSON in the user profile, written atomically. */
export class SettingsStore {
  private current: Settings;

  constructor(private readonly file: string) {
    this.current = settingsFrom(SettingsStore.read(file));
  }

  private static read(file: string): unknown {
    try {
      return JSON.parse(readFileSync(file, 'utf8'));
    } catch {
      // Missing or damaged file: start with the defaults.
      return null;
    }
  }

  get(): Settings {
    return this.current;
  }

  update(patch: SettingsPatch): Settings {
    this.current = { ...this.current, ...patch };
    mkdirSync(dirname(this.file), { recursive: true });
    const temporary = `${this.file}.tmp`;
    writeFileSync(temporary, `${JSON.stringify(this.current, null, 2)}\n`);
    renameSync(temporary, this.file);
    return this.current;
  }
}
