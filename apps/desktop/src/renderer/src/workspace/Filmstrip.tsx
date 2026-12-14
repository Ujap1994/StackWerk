import {
  useEffect,
  useRef,
  type Dispatch,
  type KeyboardEvent,
  type MouseEvent,
  type ReactElement,
} from 'react';
import { useTranslation } from 'react-i18next';

import { isMenuKey } from '../components/ContextMenu';
import { relativeTo, type Action, type Frame } from './model';
import { SharpnessCurve } from './SharpnessCurve';

export function Filmstrip({
  frames,
  selected,
  disabled,
  contributions,
  dispatch,
  onAdd,
  onMenu,
}: {
  frames: readonly Frame[];
  selected: number;
  disabled: boolean;
  /**
   * Per frame, the share of the picture (0..1) where it is in best focus
   * while the contribution map is shown (undefined for excluded frames);
   * else null.
   */
  contributions: readonly (number | undefined)[] | null;
  dispatch: Dispatch<Action>;
  onAdd: () => void;
  /** The context menu of a frame at filmstrip position `index`. */
  onMenu: (
    frame: Frame,
    index: number,
    event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>,
  ) => void;
}): ReactElement {
  const { t } = useTranslation();
  const included = frames.filter((f) => f.included).length;
  const relative = relativeTo(frames);
  const listRef = useRef<HTMLOListElement>(null);
  const percent = (value: number): number => Math.round(value * 100);

  // The selected frame stays in view, also when chosen elsewhere.
  useEffect(() => {
    listRef.current?.children[selected]?.scrollIntoView({ block: 'nearest' });
  }, [selected]);

  return (
    <aside className="filmstrip" data-testid="filmstrip" aria-label={t('filmstrip.title')}>
      <div className="panel__header">
        <h2 className="panel__title">{t('filmstrip.title')}</h2>
        <span className="panel__meta" data-testid="frame-count">
          {t('filmstrip.count', { included, total: frames.length })}
        </span>
      </div>
      <SharpnessCurve
        values={frames.map(relative)}
        included={frames.map((f) => f.included)}
        selected={selected}
        onSelect={(index) => {
          dispatch({ type: 'select', index });
        }}
      />
      <ol className="filmstrip__list" ref={listRef}>
        {frames.map((frame, index) => {
          const share = contributions?.[index];
          const sharpness = relative(frame);
          return (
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
                onContextMenu={(event) => {
                  event.preventDefault();
                  onMenu(frame, index, event);
                }}
                onKeyDown={(event) => {
                  if (isMenuKey(event)) {
                    event.preventDefault();
                    onMenu(frame, index, event);
                  }
                }}
              >
                <img src={frame.thumbnail} alt="" />
                <span className="filmstrip__index">{index + 1}</span>
                <span
                  className="filmstrip__bar"
                  aria-hidden="true"
                  style={{ width: `${percent(sharpness)}%` }}
                />
              </button>
              <div className="filmstrip__text">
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
                <span
                  className="filmstrip__meta"
                  data-testid="frame-meta"
                  data-tip={t('filmstrip.metaHelp')}
                >
                  {t('filmstrip.sharpnessValue', { value: percent(sharpness) })}
                  {typeof share === 'number'
                    ? ` · ${t('filmstrip.share', { value: share > 0 && share < 0.005 ? '<1' : percent(share) })}`
                    : null}
                </span>
              </div>
              <span className="filmstrip__move">
                <button
                  type="button"
                  className="icon-button"
                  disabled={disabled || index === 0}
                  aria-label={t('filmstrip.moveUp', { name: frame.name })}
                  data-tip={t('tips.moveUp')}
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
                  data-tip={t('tips.moveDown')}
                  onClick={() => {
                    dispatch({ type: 'move', index, by: 1 });
                  }}
                >
                  ↓
                </button>
              </span>
            </li>
          );
        })}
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
