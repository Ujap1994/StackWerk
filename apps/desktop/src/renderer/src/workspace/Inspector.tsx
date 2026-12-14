import type { KeyboardEvent, MouseEvent, ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import {
  fraction,
  METHODS,
  PRESETS,
  type FusionChoice,
  type KeptResult,
  type Progress,
  type RenderResult,
} from './model';
import { HelpTip } from '../components/HelpTip';
import { Histogram, type HistogramData } from './Histogram';
import { ResultHistory } from './ResultHistory';
import type { FusionAction } from './use-workspace';

export function Inspector({
  fusion,
  rendering,
  result,
  canRender,
  locked,
  onFusion,
  onRender,
  onRenderAll,
  onCancel,
  onExport,
  histogram,
  clipping,
  onClipping,
  history,
  onShow,
  onForget,
  onResultMenu,
}: {
  fusion: FusionChoice;
  rendering: Progress | null;
  result: RenderResult | null;
  canRender: boolean;
  /** The fusion choice cannot change (while importing or a first render runs). */
  locked: boolean;
  onFusion: (action: FusionAction) => void;
  onRender: () => void;
  onRenderAll: () => void;
  onCancel: () => void;
  onExport: () => void;
  /** The histogram of the full result; null while it is measured. */
  histogram: HistogramData | null;
  clipping: boolean;
  onClipping: (on: boolean) => void;
  history: readonly KeptResult[];
  onShow: (id: number) => void;
  onForget: (id: number) => void;
  onResultMenu: (id: number, event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>) => void;
}): ReactElement {
  const { t } = useTranslation();
  const busy = rendering !== null;
  return (
    <aside className="inspector" data-testid="inspector" aria-label={t('inspector.title')}>
      <div className="panel__header">
        <h2 className="panel__title">{t('inspector.title')}</h2>
      </div>
      <div className="inspector__body">
        <label className="control">
          <span className="control__label">{t('inspector.subject')}</span>
          <select
            data-testid="preset"
            value={fusion.preset ?? 'custom'}
            disabled={locked}
            onChange={(event) => {
              const value = event.target.value;
              if (value !== 'custom') {
                onFusion({ type: 'preset', preset: value as (typeof PRESETS)[number] });
              }
            }}
          >
            {PRESETS.map((preset) => (
              <option key={preset} value={preset}>
                {t(`inspector.presets.${preset}`)}
              </option>
            ))}
            <option value="custom" disabled>
              {t('inspector.custom')}
            </option>
          </select>
        </label>
        <fieldset className="control" disabled={locked}>
          <legend className="control__label">
            {t('inspector.method')}
            <HelpTip text={t('help.method')} page="guide/stacking#_3-choose-a-method" />
          </legend>
          {METHODS.map((method) => (
            <label key={method} className="choice">
              <input
                type="radio"
                name="method"
                value={method}
                checked={fusion.method === method}
                onChange={() => {
                  onFusion({ type: 'method', method });
                }}
              />
              <span>
                <strong>{t(`inspector.methods.${method}`)}</strong>
                <span className="choice__help">{t(`inspector.help.${method}`)}</span>
              </span>
            </label>
          ))}
        </fieldset>
        {rendering === null ? (
          <div className="inspector__render">
            <button
              type="button"
              className="button button--primary"
              data-testid="render"
              data-tip={t('tips.render')}
              data-tip-command="render"
              disabled={!canRender}
              onClick={onRender}
            >
              {t('inspector.render')}
            </button>
            <button
              type="button"
              className="button"
              data-testid="render-all"
              disabled={!canRender}
              data-tip={t('inspector.renderAllHelp')}
              data-tip-command="renderAll"
              onClick={onRenderAll}
            >
              {t('inspector.renderAll')}
            </button>
          </div>
        ) : (
          <div className="progress" data-testid="render-progress">
            <progress max={1} value={fraction(rendering)} />
            <span>
              {t('inspector.progress', {
                stage: t(`inspector.stages.${rendering.stage}`),
                done: rendering.done,
                total: rendering.total,
              })}
            </span>
            <button type="button" className="button" data-testid="cancel" onClick={onCancel}>
              {t('inspector.cancel')}
            </button>
          </div>
        )}
        {!canRender && !busy ? (
          <p className="inspector__hint">{t('inspector.needFrames')}</p>
        ) : null}
        {result !== null && !result.full ? (
          <p className="inspector__hint" data-testid="preview-note">
            {t('inspector.preview')}
          </p>
        ) : null}
        {result !== null && result.flagged.length > 0 ? (
          <p className="inspector__hint" data-testid="flagged">
            {t('inspector.flagged', { names: result.flagged.join(', ') })}
          </p>
        ) : null}
        <button
          type="button"
          className="button"
          data-testid="export"
          disabled={result === null || !result.full || busy}
          onClick={onExport}
        >
          {t('inspector.export')}
        </button>
        <ResultHistory
          history={history}
          shown={result?.id ?? null}
          disabled={busy}
          onShow={onShow}
          onForget={onForget}
          onMenu={onResultMenu}
        />
        {result === null ? null : (
          <Histogram
            data={histogram}
            clipping={clipping}
            disabled={!result.full}
            onClipping={onClipping}
          />
        )}
      </div>
    </aside>
  );
}
