import { useCallback, type CSSProperties, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import { paint, rampGradient, type DepthMap } from './contribution';

/** What the contribution map shows while it is on. */
export interface ContributionView {
  /** The map; null while it loads or when it is not available. */
  readonly map: DepthMap | null;
  /** The engine has no map for this result. */
  readonly failed: boolean;
  /** Filmstrip position and name of each frame of the stack. */
  readonly frames: readonly { readonly position: number; readonly name: string }[];
}

/** The contribution map drawn into a canvas, placed like the image. */
export function ContributionCanvas({
  map,
  style,
}: {
  map: DepthMap;
  style: CSSProperties;
}): ReactElement {
  // Drawn when the canvas appears and whenever the map changes.
  const draw = useCallback(
    (canvas: HTMLCanvasElement | null) => {
      if (canvas === null) {
        return;
      }
      canvas.width = map.width;
      canvas.height = map.height;
      const context = canvas.getContext('2d');
      if (context !== null) {
        const pixels = context.createImageData(map.width, map.height);
        pixels.data.set(paint(map));
        context.putImageData(pixels, 0, 0);
      }
    },
    [map],
  );
  return (
    <canvas
      ref={draw}
      className="viewer__image viewer__overlay"
      data-testid="contribution-map"
      style={style}
    />
  );
}

/** The legend of the contribution map, with its opacity. */
export function ContributionLegend({
  overlay,
  opacity,
  onOpacity,
}: {
  overlay: ContributionView;
  opacity: number;
  onOpacity: (opacity: number) => void;
}): ReactElement {
  const { t } = useTranslation();
  const positions = overlay.frames.map((f) => f.position);
  return (
    <div
      className="legend"
      data-testid="contribution-legend"
      onPointerDown={(event) => {
        event.stopPropagation();
      }}
    >
      <span className="legend__title">{t('viewer.contributionTitle')}</span>
      <span className="legend__ramp" style={{ background: rampGradient() }} />
      <span className="legend__ends">
        <span>{t('viewer.frameNumber', { index: Math.min(...positions) + 1 })}</span>
        <span>{t('viewer.frameNumber', { index: Math.max(...positions) + 1 })}</span>
      </span>
      <label className="legend__opacity">
        <span>{t('viewer.opacity')}</span>
        <input
          type="range"
          min={10}
          max={100}
          step={10}
          value={opacity}
          data-testid="contribution-opacity"
          onChange={(event) => {
            onOpacity(Number(event.target.value));
          }}
        />
      </label>
      {overlay.failed ? (
        <span className="legend__note">{t('viewer.contributionMissing')}</span>
      ) : overlay.map === null ? (
        <span className="legend__note">{t('viewer.contributionLoading')}</span>
      ) : (
        <span className="legend__note">{t('viewer.contributionHint')}</span>
      )}
    </div>
  );
}
