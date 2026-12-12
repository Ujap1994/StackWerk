import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { SettingsSnapshot } from '@shared/api';
import { LANGUAGE_SETTINGS, type LanguageSetting } from '@shared/i18n';

import { Modal } from './Modal';

export function SettingsDialog({
  open,
  snapshot,
  onLanguage,
  onClose,
}: {
  open: boolean;
  snapshot: SettingsSnapshot;
  onLanguage: (language: LanguageSetting) => void;
  onClose: () => void;
}): ReactElement {
  const { t } = useTranslation();
  const label = (value: LanguageSetting): string =>
    value === 'system'
      ? t('settings.system', { language: t(`languages.${snapshot.systemLanguage}`) })
      : t(`languages.${value}`);
  return (
    <Modal open={open} title={t('settings.title')} onClose={onClose} testId="settings">
      <fieldset className="field">
        <legend className="field__label">{t('settings.language')}</legend>
        <div className="segmented" role="radiogroup">
          {LANGUAGE_SETTINGS.map((value) => (
            <label key={value} className="segmented__option">
              <input
                type="radio"
                name="language"
                value={value}
                data-testid={`language-${value}`}
                checked={snapshot.settings.language === value}
                onChange={() => {
                  onLanguage(value);
                }}
              />
              <span>{label(value)}</span>
            </label>
          ))}
        </div>
        <p className="field__hint">{t('settings.languageHint')}</p>
      </fieldset>
      <div className="modal__actions">
        <button type="button" className="button" data-testid="settings-close" onClick={onClose}>
          {t('settings.close')}
        </button>
      </div>
    </Modal>
  );
}
