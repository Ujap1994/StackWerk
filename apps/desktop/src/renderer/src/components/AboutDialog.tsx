import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { AppInfo } from '@shared/api';
import type { EngineInfo } from '@shared/engine';
import { LINKS } from '@shared/links';

import { Icon } from './Icon';
import { Modal } from './Modal';

export function AboutDialog({
  open,
  appInfo,
  engineInfo,
  onOpenUrl,
  onClose,
}: {
  open: boolean;
  appInfo: AppInfo | null;
  engineInfo: EngineInfo | null;
  onOpenUrl: (url: string) => void;
  onClose: () => void;
}): ReactElement {
  const { t } = useTranslation();
  const version = appInfo?.version ?? '';
  return (
    <Modal open={open} title={t('about.title')} onClose={onClose} testId="about">
      <div className="about__hero">
        <img src="./favicon.svg" alt="" width={72} height={72} />
        <div>
          <p className="about__name">{t('app.name')}</p>
          <p className="muted" data-testid="about-version">
            {t('about.version', { version })}
          </p>
          <p className="muted">{t('app.tagline')}</p>
        </div>
      </div>
      <div className="notice" data-testid="about-disclaimer">
        <strong>{t('disclaimer.title')}.</strong> {t('disclaimer.body')}
      </div>
      <h3 className="about__section">{t('about.details')}</h3>
      <dl className="facts">
        <dt>{t('about.appVersion')}</dt>
        <dd>{version}</dd>
        <dt>{t('about.engine')}</dt>
        <dd data-testid="about-engine">
          {engineInfo === null ? '–' : `${engineInfo.version} (${engineInfo.arch})`}
        </dd>
        <dt>{t('about.electron')}</dt>
        <dd>{appInfo?.electron}</dd>
        <dt>{t('about.chromium')}</dt>
        <dd>{appInfo?.chrome}</dd>
        <dt>{t('about.node')}</dt>
        <dd>{appInfo?.node}</dd>
        <dt>{t('about.system')}</dt>
        <dd>{appInfo === null ? '' : `${appInfo.platform} · ${appInfo.arch}`}</dd>
      </dl>
      <p className="muted">{t('about.license')}</p>
      <div className="modal__actions">
        <button
          type="button"
          className="link-button"
          onClick={() => {
            onOpenUrl(LINKS.documentation);
          }}
        >
          {t('about.documentation')}
          <Icon name="link" size={14} />
        </button>
        <button
          type="button"
          className="link-button"
          onClick={() => {
            onOpenUrl(LINKS.repository);
          }}
        >
          {t('about.sourceCode')}
          <Icon name="link" size={14} />
        </button>
        <span className="modal__spacer" />
        <button type="button" className="button" data-testid="about-close" onClick={onClose}>
          {t('about.close')}
        </button>
      </div>
    </Modal>
  );
}
