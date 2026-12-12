import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { DEFAULT_SETTINGS } from '@shared/settings';

import { SettingsStore } from './settings-store';

function tempFile(): string {
  return join(mkdtempSync(join(tmpdir(), 'stackwerk-settings-')), 'nested', 'settings.json');
}

describe('SettingsStore', () => {
  it('starts with defaults when there is no file', () => {
    expect(new SettingsStore(tempFile()).get()).toEqual(DEFAULT_SETTINGS);
  });

  it('writes changes and reads them back', () => {
    const file = tempFile();
    const store = new SettingsStore(file);
    expect(store.update({ language: 'de' })).toEqual({ ...DEFAULT_SETTINGS, language: 'de' });
    expect(JSON.parse(readFileSync(file, 'utf8'))).toEqual({ ...DEFAULT_SETTINGS, language: 'de' });
    expect(new SettingsStore(file).get().language).toBe('de');
  });

  it('survives a damaged file', () => {
    const file = join(mkdtempSync(join(tmpdir(), 'stackwerk-settings-')), 'settings.json');
    writeFileSync(file, '{ not json');
    expect(new SettingsStore(file).get()).toEqual(DEFAULT_SETTINGS);
  });
});
