import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { KeptResult } from './model';

/**
 * The results of the session, newest first: click one to show it; each can
 * be removed. The shown one is marked.
 */
export function ResultHistory({
  history,
  shown,
  disabled,
  onShow,
  onForget,
}: {
  history: readonly KeptResult[];
  /** The id of the shown result. */
  shown: number | null;
  /** While rendering, results cannot be switched. */
  disabled: boolean;
  onShow: (id: number) => void;
  onForget: (id: number) => void;
}): ReactElement | null {
  const { t, i18n } = useTranslation();
  if (history.length === 0) {
    return null;
  }
  const time = new Intl.DateTimeFormat(i18n.language, { hour: '2-digit', minute: '2-digit' });
  return (
    <section className="results" data-testid="results" aria-label={t('results.title')}>
      <span className="control__label">
        {t('results.title')} · {history.length}
      </span>
      <ul className="results__list">
        {[...history].reverse().map((result) => {
          const id = result.id;
          const name =
            result.fusion.preset === null
              ? t(`inspector.methods.${result.method}`)
              : `${t(`inspector.methods.${result.method}`)} · ${t(`inspector.presets.${result.fusion.preset}`)}`;
          return (
            <li key={id} className="results__item">
              <button
                type="button"
                className={`results__show${id === shown ? ' results__show--shown' : ''}`}
                data-testid="result-entry"
                aria-pressed={id === shown}
                disabled={disabled}
                onClick={() => {
                  onShow(id);
                }}
              >
                <img className="results__thumb" src={result.preview} alt="" />
                <span className="results__text">
                  <span className="results__name">{name}</span>
                  <span className="results__meta">
                    {t('results.meta', {
                      frames: result.paths.length,
                      time: time.format(result.time),
                    })}
                  </span>
                </span>
              </button>
              <button
                type="button"
                className="icon-button"
                data-testid="result-forget"
                aria-label={t('results.forget', { name })}
                disabled={disabled}
                onClick={() => {
                  onForget(id);
                }}
              >
                ✕
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
