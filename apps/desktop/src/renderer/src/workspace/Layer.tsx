import { useEffect, useState, type ReactElement } from 'react';

import type { Tile } from './use-workspace';
import { shownZoom, snap, visibleRegion, type Region, type Size, type View } from './view';

/** Above this zoom a layer loads full-resolution detail of what is visible. */
export const DETAIL_ZOOM = 0.35;

/**
 * Loads full-resolution detail of `region` at most `maxSize` pixels large,
 * without loss when asked.
 */
export type DetailLoader = (region: Region, maxSize: number, lossless: boolean) => Promise<Tile>;

/**
 * One image in the viewer: its overview, and from about a third of full
 * size the full-resolution pixels of the visible part, loaded by `detail`.
 * `detailKey` names what the detail shows; detail of another key is not
 * shown.
 */
export function Layer({
  size,
  overview,
  view,
  viewport,
  ratio,
  detail,
  detailKey,
  imageTestId,
  tileTestId,
}: {
  size: Size;
  overview: string | null;
  view: View;
  viewport: Size;
  ratio: number;
  /** Null when there is no full-resolution detail (a quick preview). */
  detail: DetailLoader | null;
  detailKey: string;
  imageTestId: string;
  tileTestId: string;
}): ReactElement {
  const zoom = shownZoom(view, ratio);
  const [tile, setTile] = useState<(Tile & { key: string }) | null>(null);
  const { width, height } = size;

  useEffect(() => {
    if (detail === null || zoom < DETAIL_ZOOM) {
      return;
    }
    const region = visibleRegion(view, { width, height }, viewport);
    if (region === null) {
      return;
    }
    let active = true;
    const timer = setTimeout(() => {
      const maxSize = Math.ceil(Math.max(viewport.width, viewport.height) * ratio);
      // From 100 % on, every pixel is shown as it is.
      void detail(region, maxSize, zoom >= 1)
        .then((loaded) => {
          if (active) {
            setTile({ ...loaded, key: detailKey });
          }
        })
        .catch(() => undefined);
    }, 120);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [detail, detailKey, view, viewport, ratio, zoom, width, height]);

  const shownTile =
    tile !== null && detail !== null && tile.key === detailKey && zoom >= DETAIL_ZOOM ? tile : null;
  // Above 100 % pixels are shown as squares, not smoothed.
  const className = `viewer__image${zoom > 1 ? ' viewer__image--pixels' : ''}`;
  return (
    <>
      {overview === null ? null : (
        <img
          className={className}
          data-testid={imageTestId}
          src={overview}
          alt=""
          draggable={false}
          style={{
            width: width * view.zoom,
            height: height * view.zoom,
            transform: `translate(${snap(view.x, ratio)}px, ${snap(view.y, ratio)}px)`,
          }}
        />
      )}
      {shownTile === null ? null : (
        <img
          className={className}
          data-testid={tileTestId}
          src={shownTile.image}
          alt=""
          draggable={false}
          style={{
            width: shownTile.width * view.zoom,
            height: shownTile.height * view.zoom,
            transform: `translate(${snap(view.x + shownTile.x * view.zoom, ratio)}px, ${snap(view.y + shownTile.y * view.zoom, ratio)}px)`,
          }}
        />
      )}
    </>
  );
}
