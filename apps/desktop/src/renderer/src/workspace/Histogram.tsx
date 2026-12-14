import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import { HelpTip } from '../components/HelpTip';

/** The histogram of a result as the engine sends it. */
export interface HistogramData {
  readonly red: readonly number[];
  readonly green: readonly number[];
  readonly blue: readonly number[];
  readonly luminance: readonly number[];
  readonly highlights: number;
  readonly shadows: number;
  readonly pixels: number;
}

/** Height of the drawing in view-box units (the width is 256, one per value). */
const HEIGHT = 64;

/**
 * The path of one channel: bins scaled to `top`, the square root keeping
 * small counts visible next to a tall peak; an `area` is closed along the
 * bottom, a line is not.
 */
export function histogramPath(bins: readonly number[], top: number, area: boolean): string {
  const scale = top > 0 ? HEIGHT / Math.sqrt(top) : 0;
  const points = bins.map((count, i) => `${i},${(HEIGHT - Math.sqrt(count) * scale).toFixed(1)}`);
  return area ? `M0,${HEIGHT}L${points.join('L')}L255,${HEIGHT}Z` : `M${points.join('L')}`;
}

/** Percent with one decimal, and "<0.1" for tiny non-zero shares. */
export function clippedPercent(count: number, pixels: number): string {
  const share = pixels > 0 ? (count / pixels) * 100 : 0;
  return share > 0 && share < 0.05 ? '<0.1' : share.toFixed(1);
}

export function Histogram({
  data,
  clipping,
  disabled,
  onClipping,
}: {
  /** Null while it is measured. */
  data: HistogramData | null;
  clipping: boolean;
  /** Only full results can show clipping (not a quick preview). */
  disabled: boolean;
  onClipping: (on: boolean) => void;
}): ReactElement {
  const { t } = useTranslation();
  const top =
    data === null ? 0 : Math.max(...data.red, ...data.green, ...data.blue, ...data.luminance);
  return (
    <section className="histogram" data-testid="histogram" aria-label={t('histogram.title')}>
      <span className="control__label">
        {t('histogram.title')}
        <HelpTip text={t('help.histogram')} page="guide/stacking#histogram-and-clipping" />
      </span>
      <svg
        className="histogram__plot"
        viewBox={`0 0 255 ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={t('histogram.label')}
      >
        {data === null
          ? null
          : (['luminance', 'red', 'green', 'blue'] as const).map((channel) => (
              <path
                key={channel}
                className={`histogram__${channel}`}
                d={histogramPath(data[channel], top, channel === 'luminance')}
              />
            ))}
      </svg>
      <label className="choice">
        <input
          type="checkbox"
          data-testid="clipping"
          checked={clipping}
          disabled={disabled}
          onChange={(event) => {
            onClipping(event.target.checked);
          }}
        />
        <span>
          {t('histogram.clipping')}
          {data === null ? null : (
            <span className="choice__help" data-testid="clipped">
              {t('histogram.clipped', {
                highlights: clippedPercent(data.highlights, data.pixels),
                shadows: clippedPercent(data.shadows, data.pixels),
              })}
            </span>
          )}
        </span>
      </label>
    </section>
  );
}
