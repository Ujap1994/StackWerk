import { createInstance, type TFunction } from 'i18next';

import { de } from './de';
import { en, type Translation } from './en';

export { de, en };
export type { Translation };

/** Languages of the user interface. */
export const LANGUAGES = ['en', 'de'] as const;
export type Language = (typeof LANGUAGES)[number];

/** What the user can choose: a language, or the operating system's. */
export const LANGUAGE_SETTINGS = ['system', ...LANGUAGES] as const;
export type LanguageSetting = (typeof LANGUAGE_SETTINGS)[number];

export const resources: Record<Language, { translation: Translation }> = {
  en: { translation: en },
  de: { translation: de },
};

/** Fallback when the system prefers none of our languages. */
export const FALLBACK_LANGUAGE: Language = 'en';

/**
 * The first supported language in the system's preference list
 * (`de-AT` → `de`), or English.
 */
export function systemLanguage(preferred: readonly string[]): Language {
  for (const tag of preferred) {
    const base = tag.toLowerCase().split(/[-_]/u)[0];
    const match = LANGUAGES.find((language) => language === base);
    if (match !== undefined) {
      return match;
    }
  }
  return FALLBACK_LANGUAGE;
}

/** The language to show for a setting. */
export function effectiveLanguage(setting: LanguageSetting, system: Language): Language {
  return setting === 'system' ? system : setting;
}

/** Shared i18next options (main process and renderer). */
export const I18N_OPTIONS = {
  resources,
  fallbackLng: FALLBACK_LANGUAGE,
  supportedLngs: [...LANGUAGES],
  interpolation: { escapeValue: false },
  returnNull: false,
  initAsync: false,
} as const;

export type Translate = TFunction;

/** A synchronous translator for one language (used by the main process). */
export function createTranslator(language: Language): Translate {
  const instance = createInstance();
  void instance.init({ ...I18N_OPTIONS, lng: language });
  return instance.t;
}

/** All dotted keys of a translation tree, sorted. */
export function translationKeys(tree: object, prefix = ''): string[] {
  return Object.entries(tree)
    .flatMap(([key, value]: [string, unknown]) => {
      const path = prefix === '' ? key : `${prefix}.${key}`;
      return typeof value === 'object' && value !== null ? translationKeys(value, path) : [path];
    })
    .sort();
}
