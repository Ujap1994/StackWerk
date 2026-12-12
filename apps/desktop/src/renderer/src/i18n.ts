import { createInstance, type i18n } from 'i18next';
import { initReactI18next } from 'react-i18next';

import { FALLBACK_LANGUAGE, I18N_OPTIONS, type Language } from '@shared/i18n';

/** A fresh i18next instance for the UI (the language follows the settings). */
export function createI18n(language: Language = FALLBACK_LANGUAGE): i18n {
  const instance = createInstance();
  void instance.use(initReactI18next).init({ ...I18N_OPTIONS, lng: language });
  return instance;
}
