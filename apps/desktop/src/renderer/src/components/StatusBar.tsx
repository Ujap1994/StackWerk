import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { ConnectionState } from '../use-engine';

export function StatusBar({
  state,
  version,
}: {
  state: ConnectionState;
  version: string;
}): ReactElement {
  const { t, i18n } = useTranslation();
  return (
    <footer className="status-bar">
      <span className="status-bar__engine" data-testid="engine-status" data-state={state}>
        <span className={`status-dot status-dot--${state}`} />
        {t(`engine.state.${state}`)}
      </span>
      <span className="status-bar__spacer" />
      <span data-testid="status-language">
        {t(`languages.${i18n.language === 'de' ? 'de' : 'en'}`)}
      </span>
      <span data-testid="status-version">{version === '' ? '' : `v${version}`}</span>
    </footer>
  );
}
