import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { EngineView } from '../use-engine';

export function EngineCard({ engine }: { engine: EngineView }): ReactElement {
  const { t } = useTranslation();
  const { info, roundTripMs, state } = engine;
  return (
    <section className="card engine-card" data-testid="engine-card" aria-labelledby="engine-title">
      <div className="card__header">
        <h2 id="engine-title" className="card__title">
          {t('engine.title')}
        </h2>
        <span className={`badge badge--${state}`}>{t(`engine.state.${state}`)}</span>
      </div>
      {info === null ? (
        <p className="muted">{t('engine.unavailable')}</p>
      ) : (
        <dl className="facts">
          <dt>{t('engine.version')}</dt>
          <dd data-testid="engine-version">{info.version}</dd>
          <dt>{t('engine.platform')}</dt>
          <dd>
            {info.os} · {info.arch}
          </dd>
          <dt>{t('engine.threads')}</dt>
          <dd>{info.threads}</dd>
          <dt>{t('engine.build')}</dt>
          <dd>{info.debug ? t('engine.buildDebug') : t('engine.buildRelease')}</dd>
          <dt>{t('engine.roundTrip')}</dt>
          <dd data-testid="engine-round-trip">
            {roundTripMs === null ? '–' : t('engine.roundTripValue', { ms: roundTripMs })}
          </dd>
        </dl>
      )}
      <button
        type="button"
        className="button engine-card__test"
        data-testid="engine-ping"
        disabled={state !== 'ready'}
        onClick={() => {
          void engine.ping();
        }}
      >
        {t('engine.test')}
      </button>
    </section>
  );
}
