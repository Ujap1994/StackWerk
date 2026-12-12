import { describe, expect, it } from 'vitest';

import { DEFAULT_SETTINGS, parseSettingsPatch, settingsFrom } from './settings';

describe('settings', () => {
  it('reads valid values', () => {
    expect(parseSettingsPatch({ language: 'de', disclaimerAcknowledged: true })).toEqual({
      language: 'de',
      disclaimerAcknowledged: true,
    });
  });

  it('drops unknown keys and invalid values', () => {
    expect(parseSettingsPatch({ language: 'fr', disclaimerAcknowledged: 'yes', extra: 1 })).toEqual(
      {},
    );
  });

  it.each([null, 'text', 42, ['de']])('ignores %j', (value) => {
    expect(parseSettingsPatch(value)).toEqual({});
  });

  it('fills missing values with defaults', () => {
    expect(settingsFrom(null)).toEqual(DEFAULT_SETTINGS);
    expect(settingsFrom({ language: 'en' })).toEqual({ ...DEFAULT_SETTINGS, language: 'en' });
  });
});
