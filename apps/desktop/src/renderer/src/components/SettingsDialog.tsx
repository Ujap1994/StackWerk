import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { SettingsSnapshot } from '@shared/api';
import { LANGUAGE_SETTINGS, type LanguageSetting } from '@shared/i18n';
import { ACCENTS, MEMORY_RANGE, THEME_SETTINGS, type SettingsPatch } from '@shared/settings';

import { Modal } from './Modal';
import { ShortcutSettings } from './ShortcutSettings';

/** One choice of a segmented control. */
function Segmented<T extends string>({
  name,
  options,
  value,
  label,
  onChange,
}: {
  name: string;
  options: readonly T[];
  value: T;
  label: (option: T) => string;
  onChange: (option: T) => void;
}): ReactElement {
  return (
    <div className="segmented" role="radiogroup">
      {options.map((option) => (
        <label key={option} className="segmented__option">
          <input
            type="radio"
            name={name}
            value={option}
            data-testid={`${name}-${option}`}
            checked={value === option}
            onChange={() => {
              onChange(option);
            }}
          />
          <span>{label(option)}</span>
        </label>
      ))}
    </div>
  );
}

export function SettingsDialog({
  open,
  snapshot,
  memory,
  onChange,
  onChooseFolder,
  onClose,
}: {
  open: boolean;
  snapshot: SettingsSnapshot;
  /** The computer's memory in bytes (0 while unknown). */
  memory: number;
  onChange: (patch: SettingsPatch) => void;
  onChooseFolder: () => void;
  onClose: () => void;
}): ReactElement {
  const { t } = useTranslation();
  const { settings } = snapshot;
  // The automatic budget: a quarter of the memory, in GiB.
  const quarter = Math.max(MEMORY_RANGE.min, Math.round(memory / 2 ** 32));
  const languageLabel = (value: LanguageSetting): string =>
    value === 'system'
      ? t('settings.system', { language: t(`languages.${snapshot.systemLanguage}`) })
      : t(`languages.${value}`);
  return (
    <Modal open={open} title={t('settings.title')} onClose={onClose} testId="settings">
      <fieldset className="field">
        <legend className="field__label">{t('settings.language')}</legend>
        <Segmented
          name="language"
          options={LANGUAGE_SETTINGS}
          value={settings.language}
          label={languageLabel}
          onChange={(language) => {
            onChange({ language });
          }}
        />
        <p className="field__hint">{t('settings.languageHint')}</p>
      </fieldset>
      <fieldset className="field">
        <legend className="field__label">{t('settings.theme')}</legend>
        <Segmented
          name="theme"
          options={THEME_SETTINGS}
          value={settings.theme}
          label={(theme) => t(`settings.themes.${theme}`)}
          onChange={(theme) => {
            onChange({ theme });
          }}
        />
      </fieldset>
      <fieldset className="field">
        <legend className="field__label">{t('settings.accent')}</legend>
        <div className="swatches" role="radiogroup">
          {ACCENTS.map((accent) => (
            <label key={accent} className="swatch" title={t(`settings.accents.${accent}`)}>
              <input
                type="radio"
                name="accent"
                value={accent}
                data-testid={`accent-${accent}`}
                aria-label={t(`settings.accents.${accent}`)}
                checked={settings.accent === accent}
                onChange={() => {
                  onChange({ accent });
                }}
              />
              <span className="swatch__color" data-accent={accent} />
            </label>
          ))}
        </div>
      </fieldset>
      <fieldset className="field">
        <legend className="field__label">{t('settings.memory')}</legend>
        <Segmented
          name="memory"
          options={['auto', 'custom'] as const}
          value={settings.memoryGb === null ? 'auto' : 'custom'}
          label={(option) =>
            option === 'auto'
              ? t('settings.memoryAuto', { size: quarter })
              : t('settings.memoryCustom')
          }
          onChange={(option) => {
            onChange({ memoryGb: option === 'auto' ? null : quarter });
          }}
        />
        {settings.memoryGb === null ? null : (
          <label className="inline-field">
            <input
              type="number"
              data-testid="memory-gb"
              min={MEMORY_RANGE.min}
              max={MEMORY_RANGE.max}
              step={1}
              value={settings.memoryGb}
              onChange={(event) => {
                const value = Number(event.target.value);
                if (value >= MEMORY_RANGE.min && value <= MEMORY_RANGE.max) {
                  onChange({ memoryGb: value });
                }
              }}
            />
            <span>{t('settings.memoryUnit')}</span>
          </label>
        )}
        <p className="field__hint">{t('settings.memoryHint')}</p>
      </fieldset>
      <fieldset className="field">
        <legend className="field__label">{t('settings.scratch')}</legend>
        <p className="path" data-testid="scratch-folder">
          {settings.scratchFolder ?? t('settings.scratchDefault')}
        </p>
        <div className="button-row">
          <button
            type="button"
            className="button"
            data-testid="scratch-choose"
            onClick={onChooseFolder}
          >
            {t('settings.scratchChoose')}
          </button>
          <button
            type="button"
            className="button"
            data-testid="scratch-reset"
            disabled={settings.scratchFolder === null}
            onClick={() => {
              onChange({ scratchFolder: null });
            }}
          >
            {t('settings.scratchReset')}
          </button>
        </div>
        <p className="field__hint">{t('settings.scratchHint')}</p>
      </fieldset>
      <ShortcutSettings
        changes={settings.shortcuts}
        onChange={(shortcuts) => {
          onChange({ shortcuts });
        }}
      />
      <div className="modal__actions">
        <button type="button" className="button" data-testid="settings-close" onClick={onClose}>
          {t('settings.close')}
        </button>
      </div>
    </Modal>
  );
}
