import { LANGUAGE_SETTINGS, type LanguageSetting } from './i18n';

/** Settings that are stored in the user profile. */
export interface Settings {
  /** UI language; `system` follows the operating system. */
  readonly language: LanguageSetting;
  /** `true` once the user acknowledged the pre-release notice on first start. */
  readonly disclaimerAcknowledged: boolean;
}

export type SettingsPatch = Partial<Settings>;

export const DEFAULT_SETTINGS: Settings = {
  language: 'system',
  disclaimerAcknowledged: false,
};

function isLanguageSetting(value: unknown): value is LanguageSetting {
  return LANGUAGE_SETTINGS.includes(value as LanguageSetting);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/**
 * Reads a settings patch from untrusted input (the renderer or a settings
 * file): unknown keys and invalid values are dropped.
 */
export function parseSettingsPatch(value: unknown): SettingsPatch {
  if (!isRecord(value)) {
    return {};
  }
  const patch: { -readonly [K in keyof Settings]?: Settings[K] } = {};
  if (isLanguageSetting(value['language'])) {
    patch.language = value['language'];
  }
  if (typeof value['disclaimerAcknowledged'] === 'boolean') {
    patch.disclaimerAcknowledged = value['disclaimerAcknowledged'];
  }
  return patch;
}

/** Settings read from a stored file; missing or invalid values get defaults. */
export function settingsFrom(value: unknown): Settings {
  return { ...DEFAULT_SETTINGS, ...parseSettingsPatch(value) };
}
