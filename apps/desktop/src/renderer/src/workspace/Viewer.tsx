import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type PointerEvent,
  type ReactElement,
  type WheelEvent,
} from 'react';
import { useTranslation } from 'react-i18next';

import { frameAt, paint, rampGradient, type DepthMap } from './contribution';
import { Loupe } from './Loupe';
import type { Frame, RenderResult } from './model';
import type { Tile, Workspace } from './use-workspace';
import { fit, shownZoom, snap, visibleRegion, zoomTo, type Size, type View } from './view';

/** What the contribution map shows while it is on. */
export interface ContributionView {
  /** The map; null while it loads or when it is not available. */
  readonly map: DepthMap | null;
  /** The engine has no map for this result. */
  readonly failed: boolean;
  /** Filmstrip position and name of each frame of the stack. */
  readonly frames: readonly { readonly position: number; readonly name: string }[];
}

/** A click that moves less than this (pixels) picks instead of panning. */
const CLICK_SLOP = 4;

/** The contribution map drawn into a canvas, placed like the image. */
function ContributionCanvas({ map, style }: { map: DepthMap; style: CSSProperties }): ReactElement {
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

/** Above this zoom the viewer loads full-resolution detail of what is visible. */
const DETAIL_ZOOM = 0.35;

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
  contributions,
  clipping,
  onContributions,
  onPick,
}: {
  frame: Frame | null;
  frameIndex: number;
  result: RenderResult | null;
  loadTile: Workspace['loadTile'];
  /** The contribution map, while it is on (only with a result). */
  contributions: ContributionView | null;
  /** Mark clipped highlights and shadows of a full result. */
  clipping: boolean;
  onContributions: (on: boolean) => void;
  /** Selects a frame by its filmstrip position. */
  onPick: (position: number) => void;
}): ReactElement {
  const { t } = useTranslation();
  const [canvas, setCanvas] = useState<HTMLDivElement | null>(null);
  const dragRef = useRef<{ x: number; y: number; moved: number } | null>(null);
  const [opacity, setOpacity] = useState(70);
  const [loupe, setLoupe] = useState(false);
  /** The pointer in CSS pixels of the canvas, while the loupe is on. */
  const [pointer, setPointer] = useState<{ x: number; y: number } | null>(null);
  /** Screen pixels per CSS pixel: 100 % shows one image pixel on one screen pixel. */
  const ratio = window.devicePixelRatio;
  /** The frame in best focus under the pointer, and where the pointer is. */
  const [hover, setHover] = useState<{ x: number; y: number; frame: number } | null>(null);
  const overlay = result === null ? null : contributions;
  const map = overlay?.map ?? null;
  /** The stack frame under the pointer while the contribution map is on. */
  const hovered = overlay === null || hover === null ? undefined : overlay.frames[hover.frame];
  const [viewport, setViewport] = useState<Size>({ width: 800, height: 600 });
  const image: Size | null =
    result !== null
      ? { width: result.width, height: result.height }
      : frame === null
        ? null
        : { width: frame.width, height: frame.height };
  const source = result?.preview ?? frame?.thumbnail ?? null;
  const fitted = (): View => (image === null ? NO_VIEW : fit(image, viewport, ratio));
  const [shown, setShown] = useState<Shown>(() => ({
    source,
    viewport,
    view: fitted(),
    fitted: true,
  }));
  // A new image, or a resized viewport while fitted, shows the whole image again.
  let current = shown;
  if (shown.source !== source || (shown.fitted && shown.viewport !== viewport)) {
    current = { source, viewport, view: fitted(), fitted: true };
    setShown(current);
  }
  const view = current.view;
  const zoom = shownZoom(view, ratio);
  const changeView = (update: (v: View) => View): void => {
    setShown((s) => ({ ...s, view: update(s.view), fitted: false }));
  };
  const [tile, setTile] = useState<(Tile & { source: string; clipping: boolean }) | null>(null);
  /** The whole result with clipped pixels marked, while clipping is shown. */
  const [marked, setMarked] = useState<{ source: string; image: string } | null>(null);
  /** A full result: full-resolution pixels can be loaded. */
  const exact = result?.full === true;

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

  // Full-resolution detail of the visible part of a result.
  useEffect(() => {
    // A quick preview has no full-resolution detail in the engine.
    if (result === null || !result.full || zoom < DETAIL_ZOOM) {
      return;
    }
    const region = visibleRegion(view, { width: result.width, height: result.height }, viewport);
    if (region === null) {
      return;
    }
    let active = true;
    const timer = setTimeout(() => {
      const maxSize = Math.ceil(
        Math.max(viewport.width, viewport.height) * window.devicePixelRatio,
      );
      // From 100 % on, every pixel is shown as it is (PNG).
      const options = { id: result.id, lossless: zoom >= 1, clipping };
      void loadTile(region.x, region.y, region.width, region.height, maxSize, options)
        .then((loaded) => {
          if (active) {
            setTile({ ...loaded, source: result.preview, clipping });
          }
        })
        .catch(() => undefined);
    }, 120);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [result, view, viewport, loadTile, zoom, clipping]);
  const shownTile =
    tile !== null &&
    result !== null &&
    tile.source === result.preview &&
    tile.clipping === clipping &&
    zoom >= DETAIL_ZOOM
      ? tile
      : null;
  // Above 100 % pixels are shown as squares, not smoothed.
  const imageClass = `viewer__image${zoom > 1 ? ' viewer__image--pixels' : ''}`;

  const center = { x: viewport.width / 2, y: viewport.height / 2 };
  const onWheel = (event: WheelEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const factor = event.deltaY < 0 ? 1.25 : 0.8;
    changeView((v) =>
      zoomTo(
        v,
        shownZoom(v, ratio) * factor,
        { x: event.clientX - rect.left, y: event.clientY - rect.top },
        ratio,
      ),
    );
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
    if (loupe) {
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

  const caption =
    result !== null
      ? t('viewer.result', { width: result.width, height: result.height })
      : frame === null
        ? ''
        : t('viewer.frame', { index: frameIndex + 1, name: frame.name });

  return (
    <section className="viewer" data-testid="viewer">
      <div className="viewer__toolbar">
        <span className="viewer__caption" data-testid="viewer-caption">
          {caption}
        </span>
        <span className="viewer__zoom" data-testid="zoom">
          {Math.round(zoom * 100)} %
        </span>
        <button
          type="button"
          className={`button${overlay === null ? '' : ' button--active'}`}
          data-testid="contributions"
          aria-pressed={overlay !== null}
          disabled={result === null}
          title={t('viewer.contributionsHelp')}
          onClick={() => {
            setHover(null);
            onContributions(overlay === null);
          }}
        >
          {t('viewer.contributions')}
        </button>
        <button
          type="button"
          className={`button${loupe ? ' button--active' : ''}`}
          data-testid="loupe-toggle"
          aria-pressed={loupe}
          disabled={!exact}
          title={t('viewer.loupeHelp')}
          onClick={() => {
            setLoupe(!loupe);
            setPointer(null);
          }}
        >
          {t('viewer.loupe')}
        </button>
        <button
          type="button"
          className="button"
          onClick={() => {
            setShown((s) => ({ ...s, view: fitted(), fitted: true }));
          }}
        >
          {t('viewer.fit')}
        </button>
        <button
          type="button"
          className="button"
          data-testid="actual-size"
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
          onClick={() => {
            changeView((v) => zoomTo(v, shownZoom(v, ratio) * 0.8, center, ratio));
          }}
        >
          −
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label={t('viewer.zoomIn')}
          onClick={() => {
            changeView((v) => zoomTo(v, shownZoom(v, ratio) * 1.25, center, ratio));
          }}
        >
          +
        </button>
      </div>
      <div
        ref={setCanvas}
        className={`viewer__canvas${loupe && exact ? ' viewer__canvas--loupe' : ''}`}
        data-testid="viewer-canvas"
        onWheel={onWheel}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={onPointerLeave}
      >
        {base !== null && image !== null ? (
          <img
            className={imageClass}
            data-testid="viewer-image"
            src={base}
            alt=""
            draggable={false}
            style={{
              width: image.width * view.zoom,
              height: image.height * view.zoom,
              transform: `translate(${snap(view.x, ratio)}px, ${snap(view.y, ratio)}px)`,
            }}
          />
        ) : null}
        {shownTile !== null ? (
          <img
            className={imageClass}
            data-testid="viewer-tile"
            src={shownTile.image}
            alt=""
            draggable={false}
            style={{
              width: shownTile.width * view.zoom,
              height: shownTile.height * view.zoom,
              transform: `translate(${snap(view.x + shownTile.x * view.zoom, ratio)}px, ${snap(view.y + shownTile.y * view.zoom, ratio)}px)`,
            }}
          />
        ) : null}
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
              <span>
                {t('viewer.frameNumber', {
                  index: Math.min(...overlay.frames.map((f) => f.position)) + 1,
                })}
              </span>
              <span>
                {t('viewer.frameNumber', {
                  index: Math.max(...overlay.frames.map((f) => f.position)) + 1,
                })}
              </span>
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
                  setOpacity(Number(event.target.value));
                }}
              />
            </label>
            {overlay.failed ? (
              <span className="legend__note">{t('viewer.contributionMissing')}</span>
            ) : map === null ? (
              <span className="legend__note">{t('viewer.contributionLoading')}</span>
            ) : (
              <span className="legend__note">{t('viewer.contributionHint')}</span>
            )}
          </div>
        )}
        {loupe && exact && pointer !== null ? (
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
