import { describe, expect, it } from 'vitest';

import { DEFAULT_SETTINGS, parseSettingsPatch, settingsFrom, withRecent } from './settings';

describe('settings', () => {
  it('reads valid values', () => {
    expect(
      parseSettingsPatch({
        language: 'de',
        theme: 'light',
        accent: 'violet',
        disclaimerAcknowledged: true,
      }),
    ).toEqual({ language: 'de', theme: 'light', accent: 'violet', disclaimerAcknowledged: true });
  });

  it('drops unknown keys and invalid values', () => {
    expect(
      parseSettingsPatch({
        language: 'fr',
        theme: 'sepia',
        accent: 'mauve',
        disclaimerAcknowledged: 'yes',
        extra: 1,
      }),
    ).toEqual({});
  });

  it('reads memory, scratch folder and export defaults', () => {
    const defaults = {
      extension: 'png',
      depth: 8,
      colorSpace: 'display-p3',
      stripPersonal: true,
    } as const;
    expect(
      parseSettingsPatch({ memoryGb: 6, scratchFolder: '/scratch', exportDefaults: defaults }),
    ).toEqual({ memoryGb: 6, scratchFolder: '/scratch', exportDefaults: defaults });
    expect(parseSettingsPatch({ memoryGb: null, scratchFolder: null })).toEqual({
      memoryGb: null,
      scratchFolder: null,
    });
    for (const bad of [
      { memoryGb: 0.5 },
      { memoryGb: 999 },
      { memoryGb: '4' },
      { scratchFolder: '' },
      { scratchFolder: 3 },
      { exportDefaults: { ...defaults, extension: 'bmp' } },
      { exportDefaults: { ...defaults, depth: 12 } },
      { exportDefaults: { ...defaults, colorSpace: 'cmyk' } },
      { exportDefaults: { ...defaults, stripPersonal: 'no' } },
      { exportDefaults: 'tif' },
    ]) {
      expect(parseSettingsPatch(bad)).toEqual({});
    }
  });

  it('reads panel widths within their ranges', () => {
    expect(parseSettingsPatch({ panels: { filmstrip: 320.4, inspector: 260 } })).toEqual({
      panels: { filmstrip: 320, inspector: 260 },
    });
    for (const bad of [
      { panels: { filmstrip: 100, inspector: 300 } },
      { panels: { filmstrip: 300, inspector: 9999 } },
      { panels: { filmstrip: '300', inspector: 300 } },
      { panels: { filmstrip: 300 } },
      { panels: [300, 300] },
    ]) {
      expect(parseSettingsPatch(bad)).toEqual({});
    }
  });

  it('reads recent projects and keeps the newest first', () => {
    expect(parseSettingsPatch({ recentProjects: ['/a.stackwerk'] })).toEqual({
      recentProjects: ['/a.stackwerk'],
    });
    const many = Array.from({ length: 12 }, (_, i) => `/p${i}.stackwerk`);
    expect(parseSettingsPatch({ recentProjects: many }).recentProjects).toHaveLength(10);
    for (const bad of [
      { recentProjects: '/a' },
      { recentProjects: ['/a', ''] },
      { recentProjects: [3] },
    ]) {
      expect(parseSettingsPatch(bad)).toEqual({});
    }
    expect(withRecent(['/a', '/b', '/c'], '/b')).toEqual(['/b', '/a', '/c']);
    expect(withRecent(many, '/new')).toEqual(['/new', ...many.slice(0, 9)]);
  });

  it('reads changed shortcuts of known commands', () => {
    expect(
      parseSettingsPatch({ shortcuts: { loupe: 'G', fit: null, compare: 'Mod+', other: 'X' } }),
    ).toEqual({ shortcuts: { loupe: 'G', fit: null } });
    expect(parseSettingsPatch({ shortcuts: 'G' })).toEqual({});
  });

  it.each([null, 'text', 42, ['de']])('ignores %j', (value) => {
    expect(parseSettingsPatch(value)).toEqual({});
  });

  it('fills missing values with defaults', () => {
    expect(settingsFrom(null)).toEqual(DEFAULT_SETTINGS);
    expect(DEFAULT_SETTINGS).toMatchObject({ theme: 'dark', accent: 'amber' });
    expect(settingsFrom({ language: 'en' })).toEqual({ ...DEFAULT_SETTINGS, language: 'en' });
  });
});
