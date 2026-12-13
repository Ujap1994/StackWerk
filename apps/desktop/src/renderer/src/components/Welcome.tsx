import type { ReactElement, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { EngineView } from '../use-engine';
import { EngineCard } from './EngineCard';
import { Icon, type IconName } from './Icon';

const STEPS: readonly IconName[] = ['import', 'align', 'fuse', 'retouch', 'export'];

export function Welcome({
  engine,
  onRoadmap,
  children,
}: {
  engine: EngineView;
  onRoadmap: () => void;
  children?: ReactNode;
}): ReactElement {
  const { t } = useTranslation();
  return (
    <main className="welcome" data-testid="welcome">
      <img className="welcome__logo" src="./favicon.svg" alt="" width={88} height={88} />
      <h1 className="welcome__title">{t('welcome.title')}</h1>
      <p className="welcome__subtitle">{t('welcome.subtitle')}</p>
      {children}
      <ol className="steps">
        {STEPS.map((step) => (
          <li key={step} className="steps__item">
            <span className="steps__icon">
              <Icon name={step} size={22} />
            </span>
            <span className="steps__name">{t(`welcome.steps.${step}`)}</span>
            <span className="steps__text">{t(`welcome.steps.${step}Text`)}</span>
          </li>
        ))}
      </ol>
      <div className="welcome__row">
        <section className="card preview-card" aria-labelledby="preview-title">
          <h2 id="preview-title" className="card__title">
            {t('welcome.previewTitle')}
          </h2>
          <p className="preview-card__text">{t('welcome.preview')}</p>
          <button type="button" className="link-button" onClick={onRoadmap}>
            {t('welcome.roadmap')}
            <Icon name="link" size={14} />
          </button>
        </section>
        <EngineCard engine={engine} />
      </div>
    </main>
  );
}
