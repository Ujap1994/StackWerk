import type { Dispatch, ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { Action, Frame } from './model';

export function Filmstrip({
  frames,
  selected,
  disabled,
  dispatch,
  onAdd,
}: {
  frames: readonly Frame[];
  selected: number;
  disabled: boolean;
  dispatch: Dispatch<Action>;
  onAdd: () => void;
}): ReactElement {
  const { t } = useTranslation();
  const included = frames.filter((f) => f.included).length;
  return (
    <aside className="filmstrip" data-testid="filmstrip" aria-label={t('filmstrip.title')}>
      <div className="panel__header">
        <h2 className="panel__title">{t('filmstrip.title')}</h2>
        <span className="panel__meta" data-testid="frame-count">
          {t('filmstrip.count', { included, total: frames.length })}
        </span>
      </div>
      <ol className="filmstrip__list">
        {frames.map((frame, index) => (
          <li
            key={frame.path}
            className={`filmstrip__item${index === selected ? ' filmstrip__item--selected' : ''}${frame.included ? '' : ' filmstrip__item--excluded'}`}
            data-testid="frame"
          >
            <button
              type="button"
              className="filmstrip__thumb"
              onClick={() => {
                dispatch({ type: 'select', index });
              }}
              aria-current={index === selected}
              title={frame.name}
            >
              <img src={frame.thumbnail} alt="" />
              <span className="filmstrip__index">{index + 1}</span>
            </button>
            <label className="filmstrip__name">
              <input
                type="checkbox"
                checked={frame.included}
                disabled={disabled}
                aria-label={t('filmstrip.include', { name: frame.name })}
                onChange={() => {
                  dispatch({ type: 'toggle', index });
                }}
              />
              <span className="filmstrip__label">{frame.name}</span>
            </label>
            <span className="filmstrip__move">
              <button
                type="button"
                className="icon-button"
                disabled={disabled || index === 0}
                aria-label={t('filmstrip.moveUp', { name: frame.name })}
                onClick={() => {
                  dispatch({ type: 'move', index, by: -1 });
                }}
              >
                ↑
              </button>
              <button
                type="button"
                className="icon-button"
                disabled={disabled || index === frames.length - 1}
                aria-label={t('filmstrip.moveDown', { name: frame.name })}
                onClick={() => {
                  dispatch({ type: 'move', index, by: 1 });
                }}
              >
                ↓
              </button>
            </span>
          </li>
        ))}
      </ol>
      <div className="panel__footer">
        <button type="button" className="button" disabled={disabled} onClick={onAdd}>
          {t('filmstrip.add')}
        </button>
        <button
          type="button"
          className="button"
          disabled={disabled}
          onClick={() => {
            dispatch({ type: 'clear' });
          }}
        >
          {t('filmstrip.clear')}
        </button>
      </div>
    </aside>
  );
}
