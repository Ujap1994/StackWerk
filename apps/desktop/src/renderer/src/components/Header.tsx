import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import { Icon } from './Icon';

export function Header({
  onSettings,
  onAbout,
}: {
  onSettings: () => void;
  onAbout: () => void;
}): ReactElement {
  const { t } = useTranslation();
  return (
    <header className="header">
      <img className="header__logo" src="./favicon.svg" alt="" width={22} height={22} />
      <span className="header__name">{t('app.name')}</span>
      <span className="header__tagline">{t('app.tagline')}</span>
      <span className="header__spacer" />
      <button
        type="button"
        className="icon-button"
        aria-label={t('toolbar.settings')}
        data-tip={t('toolbar.settings')}
        data-tip-command="settings"
        data-testid="open-settings"
        onClick={onSettings}
      >
        <Icon name="settings" />
      </button>
      <button
        type="button"
        className="icon-button"
        aria-label={t('toolbar.about')}
        data-tip={t('toolbar.about')}
        data-testid="open-about"
        onClick={onAbout}
      >
        <Icon name="info" />
      </button>
    </header>
  );
}
