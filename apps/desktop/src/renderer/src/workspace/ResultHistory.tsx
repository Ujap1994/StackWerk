import type { KeyboardEvent, MouseEvent, ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import { isMenuKey } from '../components/ContextMenu';
import { HelpTip } from '../components/HelpTip';
import { fusionLabel } from './labels';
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
  onMenu,
}: {
  history: readonly KeptResult[];
  /** The id of the shown result. */
  shown: number | null;
  /** While rendering, results cannot be switched. */
  disabled: boolean;
  onShow: (id: number) => void;
  onForget: (id: number) => void;
  /** The context menu of result `id`. */
  onMenu: (id: number, event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>) => void;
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
        <HelpTip
          text={t('help.results')}
          page="guide/stacking#several-methods-and-the-result-history"
        />
      </span>
      <ul className="results__list">
        {[...history].reverse().map((result) => {
          const id = result.id;
          const name = fusionLabel(t, result.method, result.fusion.preset);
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
                onContextMenu={(event) => {
                  event.preventDefault();
                  onMenu(id, event);
                }}
                onKeyDown={(event) => {
                  if (isMenuKey(event)) {
                    event.preventDefault();
                    onMenu(id, event);
                  }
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
                data-tip={t('results.forget', { name })}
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
