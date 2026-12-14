import { useState, type MouseEvent, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import { HelpTip } from '../components/HelpTip';

/** Height of the drawing in view-box units (the width is 100). */
const HEIGHT = 40;
/** Room above the highest point and below the lowest. */
const PAD = { top: 4, bottom: 3 };

/** The x of frame `index` of `count` in view-box units (1..99, so marks at the ends show). */
function xOf(index: number, count: number): number {
  return count > 1 ? 1 + (index / (count - 1)) * 98 : 50;
}

/**
 * A curve of each frame's sharpness along the filmstrip: dips show frames
 * with little in focus (or blurred by movement). The selected frame is
 * marked; excluded frames get a tick at the bottom. Pointing at the curve
 * names the frame, a click selects it.
 */
export function SharpnessCurve({
  values,
  included,
  selected,
  onSelect,
}: {
  /** Relative sharpness (0..1) per frame in filmstrip order. */
  values: readonly number[];
  included: readonly boolean[];
  selected: number;
  onSelect: (index: number) => void;
}): ReactElement {
  const { t } = useTranslation();
  const [hover, setHover] = useState<number | null>(null);
  const count = values.length;
  const yOf = (value: number): number =>
    HEIGHT - PAD.bottom - value * (HEIGHT - PAD.top - PAD.bottom);
  const points = values.map((v, i) => `${xOf(i, count).toFixed(2)},${yOf(v).toFixed(2)}`);
  const sharpest = values.indexOf(Math.max(...values));

  /** The frame nearest to the pointer. */
  const frameAt = (event: MouseEvent<SVGSVGElement>): number => {
    const box = event.currentTarget.getBoundingClientRect();
    const ratio = box.width > 0 ? (event.clientX - box.left) / box.width : 0;
    return Math.min(count - 1, Math.max(0, Math.round(ratio * (count - 1))));
  };
  const percent = (value: number): number => Math.round(value * 100);

  return (
    <figure className="curve" data-testid="sharpness-curve">
      <figcaption className="curve__title">
        {t('filmstrip.sharpness')}
        <HelpTip text={t('help.sharpness')} page="guide/stacking#sharpness-of-every-frame" />
      </figcaption>
      <svg
        className="curve__plot"
        viewBox={`0 0 100 ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={t('filmstrip.curveLabel', { count, best: sharpest + 1 })}
        onPointerMove={(event) => {
          setHover(frameAt(event));
        }}
        onPointerLeave={() => {
          setHover(null);
        }}
        onClick={(event) => {
          onSelect(frameAt(event));
        }}
      >
        <polygon className="curve__area" points={`0,${HEIGHT} ${points.join(' ')} 100,${HEIGHT}`} />
        <polyline className="curve__line" points={points.join(' ')} />
        <path
          className="curve__excluded"
          data-testid="curve-excluded"
          d={included
            .flatMap((on, i) =>
              on ? [] : [`M${xOf(i, count).toFixed(2)} ${HEIGHT - 4}V${HEIGHT}`],
            )
            .join('')}
        />
        {hover === null ? null : (
          <line
            className="curve__hover"
            x1={xOf(hover, count)}
            x2={xOf(hover, count)}
            y1={0}
            y2={HEIGHT}
          />
        )}
        <line
          className="curve__selected"
          data-testid="curve-selected"
          x1={xOf(selected, count)}
          x2={xOf(selected, count)}
          y1={0}
          y2={HEIGHT}
        />
      </svg>
      {values.map((value, i) =>
        i === hover ? (
          <span
            key="tip"
            className="curve__tip"
            data-testid="curve-tip"
            style={{ left: `${xOf(i, count)}%` }}
          >
            {t('filmstrip.curveTip', { index: i + 1, value: percent(value) })}
          </span>
        ) : null,
      )}
    </figure>
  );
}
