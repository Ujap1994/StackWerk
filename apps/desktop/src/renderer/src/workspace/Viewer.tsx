import {
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type Ref,
  type PointerEvent,
  type ReactElement,
  type WheelEvent,
} from 'react';
import { useTranslation } from 'react-i18next';

import { frameAt } from './contribution';
import { ContributionCanvas, ContributionLegend, type ContributionView } from './Contributions';
import { fusionLabel } from './labels';
import { Layer, type DetailLoader } from './Layer';
import { Loupe } from './Loupe';
import type { Frame, KeptResult, RenderResult } from './model';
import type { Workspace } from './use-workspace';
import { fit, shownZoom, zoomTo, type Size, type View } from './view';

export type { ContributionView } from './Contributions';

/** How the viewer compares the shown result with something else. */
export const COMPARE_MODES = ['off', 'split', 'side'] as const;
export type CompareMode = (typeof COMPARE_MODES)[number];

/** The compare mode after each one. */
const NEXT_MODE: Readonly<Record<CompareMode, CompareMode>> = {
  off: 'split',
  split: 'side',
  side: 'off',
};

/** What the shown result can be compared with. */
export type CompareSource =
  | {
      readonly kind: 'frame';
      readonly key: string;
      readonly label: string;
      readonly path: string;
      /** Its position among the result's frames. */
      readonly frame: number;
    }
  | {
      readonly kind: 'result';
      readonly key: string;
      readonly label: string;
      readonly result: KeptResult;
    };

/** What commands and shortcuts can do in the viewer. */
export interface ViewerHandle {
  fit(): void;
  actualSize(): void;
  zoomIn(): void;
  zoomOut(): void;
  /** Turns the loupe on or off (full results only, not while comparing). */
  toggleLoupe(): void;
  /** Off → split → side by side → off (full results with something to compare with). */
  cycleCompare(): void;
  /** Compares with the source of `key` (split, unless already comparing). */
  compareWith(key: string): void;
}

/** A click that moves less than this (pixels) picks instead of panning. */
const CLICK_SLOP = 4;
/** One arrow key press moves the split this far (fraction of the width). */
const SPLIT_STEP = 0.05;

const NO_VIEW: View = { zoom: 1, x: 0, y: 0 };

/** What the viewer shows: the view of one image, fitted until the user zooms or pans. */
interface Shown {
  readonly source: string | null;
  readonly viewport: Size;
  readonly view: View;
  readonly fitted: boolean;
}

export function Viewer({
  frame,
  frameIndex,
  result,
  loadTile,
  loadFrameTile,
  contributions,
  clipping,
  compareSources,
  onContributions,
  onPick,
  onMenu,
  ref,
}: {
  frame: Frame | null;
  frameIndex: number;
  result: RenderResult | null;
  loadTile: Workspace['loadTile'];
  loadFrameTile: Workspace['loadFrameTile'];
  /** The contribution map, while it is on (only with a result). */
  contributions: ContributionView | null;
  /** Mark clipped highlights and shadows of a full result. */
  clipping: boolean;
  /** What a full result can be compared with (the first is chosen at first). */
  compareSources: readonly CompareSource[];
  onContributions: (on: boolean) => void;
  /** Selects a frame by its filmstrip position. */
  onPick: (position: number) => void;
  /** The context menu of the image. */
  onMenu: (event: MouseEvent<HTMLElement>) => void;
  ref?: Ref<ViewerHandle>;
}): ReactElement {
  const { t } = useTranslation();
  const [canvas, setCanvas] = useState<HTMLDivElement | null>(null);
  const dragRef = useRef<{ x: number; y: number; moved: number } | null>(null);
  const splitRef = useRef<{ x: number; split: number } | null>(null);
  const [opacity, setOpacity] = useState(70);
  const [loupe, setLoupe] = useState(false);
  const [mode, setMode] = useState<CompareMode>('off');
  const [withKey, setWithKey] = useState<string | null>(null);
  const [split, setSplit] = useState(0.5);
  /** The pointer in CSS pixels of the canvas, while the loupe is on. */
  const [pointer, setPointer] = useState<{ x: number; y: number } | null>(null);
  /** Screen pixels per CSS pixel: 100 % shows one image pixel on one screen pixel. */
  const ratio = window.devicePixelRatio;
  /** The frame in best focus under the pointer, and where the pointer is. */
  const [hover, setHover] = useState<{ x: number; y: number; frame: number } | null>(null);
  const [viewport, setViewport] = useState<Size>({ width: 800, height: 600 });

  /** A full result: full-resolution pixels can be loaded. */
  const exact = result?.full === true;
  const other = compareSources.find((s) => s.key === withKey) ?? compareSources[0];
  const comparing = exact && mode !== 'off' && other !== undefined ? other : null;
  const side = comparing !== null && mode === 'side';
  // Side by side, each image has half of the canvas.
  const pane: Size = side ? { width: viewport.width / 2, height: viewport.height } : viewport;
  const overlay = result === null || comparing !== null ? null : contributions;
  const map = overlay?.map ?? null;
  /** The stack frame under the pointer while the contribution map is on. */
  const hovered = overlay === null || hover === null ? undefined : overlay.frames[hover.frame];
  const lens = loupe && exact && comparing === null;

  const image: Size | null =
    result !== null
      ? { width: result.width, height: result.height }
      : frame === null
        ? null
        : { width: frame.width, height: frame.height };
  const source = result?.preview ?? frame?.thumbnail ?? null;
  const fitted = (): View => (image === null ? NO_VIEW : fit(image, pane, ratio));
  const [shown, setShown] = useState<Shown>(() => ({
    source,
    viewport: pane,
    view: fitted(),
    fitted: true,
  }));
  // A new image, or a resized viewport while fitted, shows the whole image again.
  let current = shown;
  const resized = shown.viewport.width !== pane.width || shown.viewport.height !== pane.height;
  if (shown.source !== source || (shown.fitted && resized)) {
    current = { source, viewport: pane, view: fitted(), fitted: true };
    setShown(current);
  }
  const view = current.view;
  const zoom = shownZoom(view, ratio);
  const changeView = (update: (v: View) => View): void => {
    setShown((s) => ({ ...s, view: update(s.view), fitted: false }));
  };
  /** The whole result with clipped pixels marked, while clipping is shown. */
  const [marked, setMarked] = useState<{ source: string; image: string } | null>(null);
  /** The whole compared frame, aligned like the result. */
  const [frameView, setFrameView] = useState<{ key: string; image: string } | null>(null);

  useEffect(() => {
    if (canvas === null) {
      return;
    }
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const box = entry.contentRect;
        setViewport({ width: Math.max(1, box.width), height: Math.max(1, box.height) });
      }
    });
    observer.observe(canvas);
    return () => {
      observer.disconnect();
    };
  }, [canvas]);

  // The whole result with marks for clipped pixels.
  useEffect(() => {
    if (result === null || !result.full || !clipping) {
      return;
    }
    let active = true;
    const source = result.preview;
    const options = { id: result.id, lossless: false, clipping: true };
    loadTile(0, 0, result.width, result.height, 2048, options).then(
      (loaded) => {
        if (active) {
          setMarked({ source, image: loaded.image });
        }
      },
      () => undefined,
    );
    return () => {
      active = false;
    };
  }, [result, clipping, loadTile]);
  const base =
    clipping && marked !== null && marked.source === result?.preview ? marked.image : source;

  // Full-resolution detail of the result, and of what it is compared with.
  const resultId = result?.id ?? null;
  const detail = useMemo<DetailLoader | null>(
    () =>
      exact
        ? (region, maxSize, lossless) =>
            loadTile(region.x, region.y, region.width, region.height, maxSize, {
              id: resultId,
              lossless,
              clipping,
            })
        : null,
    [exact, resultId, clipping, loadTile],
  );
  const otherResult = comparing?.kind === 'result' ? comparing.result : null;
  const otherFrame = comparing?.kind === 'frame' ? comparing : null;
  const otherId = otherResult?.id ?? null;
  const framePath = otherFrame?.path ?? null;
  const frameNumber = otherFrame?.frame ?? 0;
  const otherDetail = useMemo<DetailLoader | null>(() => {
    if (otherId !== null) {
      return (region, maxSize, lossless) =>
        loadTile(region.x, region.y, region.width, region.height, maxSize, {
          id: otherId,
          lossless,
          clipping: false,
        });
    }
    return framePath === null
      ? null
      : (region, maxSize, lossless) =>
          loadFrameTile(framePath, frameNumber, resultId, region, maxSize, lossless);
  }, [otherId, framePath, frameNumber, resultId, loadTile, loadFrameTile]);
  const frameKey = framePath === null ? null : `${String(resultId)}|${framePath}`;
  const width = result?.width ?? 0;
  const height = result?.height ?? 0;
  useEffect(() => {
    if (frameKey === null || otherDetail === null) {
      return;
    }
    let active = true;
    otherDetail({ x: 0, y: 0, width, height }, 2048, false).then(
      (loaded) => {
        if (active) {
          setFrameView({ key: frameKey, image: loaded.image });
        }
      },
      () => undefined,
    );
    return () => {
      active = false;
    };
  }, [frameKey, otherDetail, width, height]);

  const center = { x: pane.width / 2, y: pane.height / 2 };
  const onWheel = (event: WheelEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const factor = event.deltaY < 0 ? 1.25 : 0.8;
    // Side by side, the pointer is in one of the two halves.
    const anchor = {
      x: (event.clientX - rect.left) % pane.width,
      y: event.clientY - rect.top,
    };
    changeView((v) => zoomTo(v, shownZoom(v, ratio) * factor, anchor, ratio));
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>): void => {
    dragRef.current = { x: event.clientX, y: event.clientY, moved: 0 };
  };
  /** The frame in best focus at the pointer, while the contribution map is on. */
  const pointAt = (event: PointerEvent<HTMLDivElement>): void => {
    if (map === null || result === null) {
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const x = event.clientX - rect.left;
    const y = event.clientY - rect.top;
    const found = frameAt(
      map,
      (x - view.x) / view.zoom,
      (y - view.y) / view.zoom,
      result.width,
      result.height,
    );
    setHover(found === null ? null : { x, y, frame: found });
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>): void => {
    pointAt(event);
    if (lens) {
      const rect = event.currentTarget.getBoundingClientRect();
      setPointer({ x: event.clientX - rect.left, y: event.clientY - rect.top });
    }
    const start = dragRef.current;
    if (start === null) {
      return;
    }
    const dx = event.clientX - start.x;
    const dy = event.clientY - start.y;
    dragRef.current = {
      x: event.clientX,
      y: event.clientY,
      moved: start.moved + Math.abs(dx) + Math.abs(dy),
    };
    changeView((v) => ({ ...v, x: v.x + dx, y: v.y + dy }));
  };
  const onPointerUp = (): void => {
    const drag = dragRef.current;
    dragRef.current = null;
    // A click on the contribution map selects the frame under it.
    if (drag !== null && drag.moved < CLICK_SLOP && hovered !== undefined) {
      onPick(hovered.position);
    }
  };
  const onPointerLeave = (): void => {
    dragRef.current = null;
    setHover(null);
    setPointer(null);
  };
  const moveSplit = (to: number): void => {
    setSplit(Math.min(0.95, Math.max(0.05, to)));
  };
  const onSplitKey = (event: KeyboardEvent<HTMLDivElement>): void => {
    const steps: Record<string, number> = { ArrowLeft: -SPLIT_STEP, ArrowRight: SPLIT_STEP };
    const step = steps[event.key];
    if (step !== undefined) {
      event.preventDefault();
      moveSplit(split + step);
    }
  };

  const fitView = (): void => {
    setShown((s) => ({ ...s, view: fitted(), fitted: true }));
  };
  const zoomBy = (factor: number): void => {
    changeView((v) => zoomTo(v, shownZoom(v, ratio) * factor, center, ratio));
  };
  const toggleLoupe = (): void => {
    setLoupe(!loupe);
    setPointer(null);
  };
  useImperativeHandle(ref, () => ({
    fit: fitView,
    actualSize: () => {
      changeView((v) => zoomTo(v, 1, center, ratio));
    },
    zoomIn: () => {
      zoomBy(1.25);
    },
    zoomOut: () => {
      zoomBy(0.8);
    },
    toggleLoupe: () => {
      if (exact && comparing === null) {
        toggleLoupe();
      }
    },
    cycleCompare: () => {
      if (exact && compareSources.length > 0) {
        setMode(NEXT_MODE[comparing === null ? 'off' : mode]);
      }
    },
    compareWith: (key) => {
      setWithKey(key);
      if (comparing === null) {
        setMode('split');
      }
    },
  }));

  const caption =
    result !== null
      ? t('viewer.result', { width: result.width, height: result.height })
      : frame === null
        ? ''
        : t('viewer.frame', { index: frameIndex + 1, name: frame.name });
  const resultLabel = result === null ? '' : fusionLabel(t, result.method, result.fusion.preset);

  const layer =
    image === null ? null : (
      <Layer
        size={image}
        overview={base}
        view={view}
        viewport={pane}
        ratio={ratio}
        detail={detail}
        detailKey={`${String(result?.preview)}|${String(clipping)}`}
        imageTestId="viewer-image"
        tileTestId="viewer-tile"
      />
    );
  const otherLayer =
    comparing === null ? null : (
      <Layer
        size={otherResult ?? { width, height }}
        overview={otherResult?.preview ?? (frameView?.key === frameKey ? frameView.image : null)}
        view={view}
        viewport={pane}
        ratio={ratio}
        detail={otherDetail}
        detailKey={comparing.key}
        imageTestId="compare-image"
        tileTestId="compare-tile"
      />
    );

  return (
    <section className="viewer" data-testid="viewer">
      <div className="viewer__toolbar">
        <span className="viewer__caption" data-testid="viewer-caption">
          {caption}
        </span>
        <span className="viewer__zoom" data-testid="zoom">
          {Math.round(zoom * 100)} %
        </span>
        <select
          className="viewer__select"
          data-testid="compare"
          aria-label={t('viewer.compare')}
          data-tip={t('viewer.compareHelp')}
          data-tip-command="compare"
          value={comparing === null ? 'off' : mode}
          disabled={!exact || compareSources.length === 0}
          onChange={(event) => {
            setMode(event.target.value as CompareMode);
          }}
        >
          {COMPARE_MODES.map((option) => (
            <option key={option} value={option}>
              {t(`viewer.compareModes.${option}`)}
            </option>
          ))}
        </select>
        {comparing === null ? null : (
          <select
            className="viewer__select"
            data-testid="compare-with"
            aria-label={t('viewer.compareWith')}
            value={comparing.key}
            onChange={(event) => {
              setWithKey(event.target.value);
            }}
          >
            {compareSources.map((option) => (
              <option key={option.key} value={option.key}>
                {option.label}
              </option>
            ))}
          </select>
        )}
        <button
          type="button"
          className={`button${overlay === null ? '' : ' button--active'}`}
          data-testid="contributions"
          aria-pressed={overlay !== null}
          disabled={result === null || comparing !== null}
          data-tip={t('viewer.contributionsHelp')}
          data-tip-command="contributions"
          onClick={() => {
            setHover(null);
            onContributions(overlay === null);
          }}
        >
          {t('viewer.contributions')}
        </button>
        <button
          type="button"
          className={`button${lens ? ' button--active' : ''}`}
          data-testid="loupe-toggle"
          aria-pressed={lens}
          disabled={!exact || comparing !== null}
          data-tip={t('viewer.loupeHelp')}
          data-tip-command="loupe"
          onClick={toggleLoupe}
        >
          {t('viewer.loupe')}
        </button>
        <button
          type="button"
          className="button"
          data-tip={t('tips.fit')}
          data-tip-command="fit"
          onClick={fitView}
        >
          {t('viewer.fit')}
        </button>
        <button
          type="button"
          className="button"
          data-testid="actual-size"
          data-tip={t('tips.actual')}
          data-tip-command="actualSize"
          onClick={() => {
            changeView((v) => zoomTo(v, 1, center, ratio));
          }}
        >
          {t('viewer.actual')}
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label={t('viewer.zoomOut')}
          data-tip={t('viewer.zoomOut')}
          data-tip-command="zoomOut"
          onClick={() => {
            zoomBy(0.8);
          }}
        >
          −
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label={t('viewer.zoomIn')}
          data-tip={t('viewer.zoomIn')}
          data-tip-command="zoomIn"
          onClick={() => {
            zoomBy(1.25);
          }}
        >
          +
        </button>
      </div>
      <div
        ref={setCanvas}
        className={`viewer__canvas${lens ? ' viewer__canvas--loupe' : ''}`}
        data-testid="viewer-canvas"
        onWheel={onWheel}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={onPointerLeave}
        onContextMenu={(event) => {
          event.preventDefault();
          onMenu(event);
        }}
      >
        {side ? (
          <div className="viewer__panes" data-testid="compare-panes">
            <div className="viewer__pane">
              {layer}
              <span className="viewer__label">{resultLabel}</span>
            </div>
            <div className="viewer__pane">
              {otherLayer}
              <span className="viewer__label">{comparing.label}</span>
            </div>
          </div>
        ) : (
          <>
            {layer}
            {comparing === null ? null : (
              <>
                <div
                  className="viewer__clip"
                  style={{ clipPath: `inset(0 0 0 ${split * viewport.width}px)` }}
                >
                  {otherLayer}
                </div>
                <div
                  className="viewer__divider"
                  data-testid="compare-divider"
                  role="separator"
                  aria-orientation="vertical"
                  aria-label={t('viewer.compareDivider')}
                  aria-valuemin={5}
                  aria-valuemax={95}
                  aria-valuenow={Math.round(split * 100)}
                  tabIndex={0}
                  style={{ left: split * viewport.width }}
                  onKeyDown={onSplitKey}
                  onPointerDown={(event) => {
                    event.stopPropagation();
                    event.currentTarget.setPointerCapture(event.pointerId);
                    splitRef.current = { x: event.clientX, split };
                  }}
                  onPointerMove={(event) => {
                    const start = splitRef.current;
                    if (start !== null) {
                      event.stopPropagation();
                      moveSplit(start.split + (event.clientX - start.x) / viewport.width);
                    }
                  }}
                  onPointerUp={() => {
                    splitRef.current = null;
                  }}
                />
                <span className="viewer__label">{resultLabel}</span>
                <span className="viewer__label viewer__label--right">{comparing.label}</span>
              </>
            )}
          </>
        )}
        {map !== null && image !== null ? (
          <ContributionCanvas
            map={map}
            style={{
              width: image.width * view.zoom,
              height: image.height * view.zoom,
              transform: `translate(${view.x}px, ${view.y}px)`,
              opacity: opacity / 100,
            }}
          />
        ) : null}
        {hovered === undefined || hover === null ? null : (
          <span
            className="viewer__tip"
            data-testid="contribution-tip"
            style={{ left: hover.x + 14, top: hover.y + 14 }}
          >
            {t('viewer.contributionTip', { index: hovered.position + 1, name: hovered.name })}
          </span>
        )}
        {overlay === null ? null : (
          <ContributionLegend overlay={overlay} opacity={opacity} onOpacity={setOpacity} />
        )}
        {lens && pointer !== null ? (
          <Loupe
            result={result}
            view={view}
            ratio={ratio}
            pointer={pointer}
            clipping={clipping}
            loadTile={loadTile}
          />
        ) : null}
        {result === null ? <p className="viewer__hint">{t('viewer.hint')}</p> : null}
      </div>
    </section>
  );
}
