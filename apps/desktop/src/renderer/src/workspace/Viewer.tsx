import {
  useEffect,
  useRef,
  useState,
  type PointerEvent,
  type ReactElement,
  type WheelEvent,
} from 'react';
import { useTranslation } from 'react-i18next';

import type { Frame, RenderResult } from './model';
import type { Tile, Workspace } from './use-workspace';
import { fit, visibleRegion, zoomTo, type Size, type View } from './view';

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
}: {
  frame: Frame | null;
  frameIndex: number;
  result: RenderResult | null;
  loadTile: Workspace['loadTile'];
}): ReactElement {
  const { t } = useTranslation();
  const [canvas, setCanvas] = useState<HTMLDivElement | null>(null);
  const dragRef = useRef<{ x: number; y: number } | null>(null);
  const [viewport, setViewport] = useState<Size>({ width: 800, height: 600 });
  const image: Size | null =
    result !== null
      ? { width: result.width, height: result.height }
      : frame === null
        ? null
        : { width: frame.width, height: frame.height };
  const source = result?.preview ?? frame?.thumbnail ?? null;
  const fitted = (): View => (image === null ? NO_VIEW : fit(image, viewport));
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
  const changeView = (update: (v: View) => View): void => {
    setShown((s) => ({ ...s, view: update(s.view), fitted: false }));
  };
  const [tile, setTile] = useState<(Tile & { source: string }) | null>(null);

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

  // Full-resolution detail of the visible part of a result.
  useEffect(() => {
    // A quick preview has no full-resolution detail in the engine.
    if (result === null || !result.full || view.zoom < DETAIL_ZOOM) {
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
      void loadTile(region.x, region.y, region.width, region.height, maxSize)
        .then((loaded) => {
          if (active) {
            setTile({ ...loaded, source: result.preview });
          }
        })
        .catch(() => undefined);
    }, 120);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [result, view, viewport, loadTile]);
  const shownTile =
    tile !== null && result !== null && tile.source === result.preview && view.zoom >= DETAIL_ZOOM
      ? tile
      : null;

  const center = { x: viewport.width / 2, y: viewport.height / 2 };
  const onWheel = (event: WheelEvent<HTMLDivElement>): void => {
    const rect = event.currentTarget.getBoundingClientRect();
    const factor = event.deltaY < 0 ? 1.25 : 0.8;
    changeView((v) =>
      zoomTo(v, v.zoom * factor, { x: event.clientX - rect.left, y: event.clientY - rect.top }),
    );
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>): void => {
    dragRef.current = { x: event.clientX, y: event.clientY };
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>): void => {
    const start = dragRef.current;
    if (start === null) {
      return;
    }
    dragRef.current = { x: event.clientX, y: event.clientY };
    changeView((v) => ({
      ...v,
      x: v.x + event.clientX - start.x,
      y: v.y + event.clientY - start.y,
    }));
  };
  const onPointerUp = (): void => {
    dragRef.current = null;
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
          {Math.round(view.zoom * 100)} %
        </span>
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
            changeView((v) => zoomTo(v, 1, center));
          }}
        >
          {t('viewer.actual')}
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label={t('viewer.zoomOut')}
          onClick={() => {
            changeView((v) => zoomTo(v, v.zoom * 0.8, center));
          }}
        >
          −
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label={t('viewer.zoomIn')}
          onClick={() => {
            changeView((v) => zoomTo(v, v.zoom * 1.25, center));
          }}
        >
          +
        </button>
      </div>
      <div
        ref={setCanvas}
        className="viewer__canvas"
        data-testid="viewer-canvas"
        onWheel={onWheel}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerLeave={onPointerUp}
      >
        {source !== null && image !== null ? (
          <img
            className="viewer__image"
            src={source}
            alt=""
            draggable={false}
            style={{
              width: image.width * view.zoom,
              height: image.height * view.zoom,
              transform: `translate(${view.x}px, ${view.y}px)`,
            }}
          />
        ) : null}
        {shownTile !== null ? (
          <img
            className="viewer__image"
            data-testid="viewer-tile"
            src={shownTile.image}
            alt=""
            draggable={false}
            style={{
              width: shownTile.width * view.zoom,
              height: shownTile.height * view.zoom,
              transform: `translate(${view.x + shownTile.x * view.zoom}px, ${view.y + shownTile.y * view.zoom}px)`,
            }}
          />
        ) : null}
        {result === null ? <p className="viewer__hint">{t('viewer.hint')}</p> : null}
      </div>
    </section>
  );
}
