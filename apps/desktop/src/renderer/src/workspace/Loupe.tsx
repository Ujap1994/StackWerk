import { useEffect, useMemo, useRef, useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { RenderResult } from './model';
import type { Tile, Workspace } from './use-workspace';
import { LOUPE_SIZE, loupeRegion, loupeZoom, type Region, type View } from './view';

/** A loaded loupe tile and what it was loaded for. */
interface LoupeTile extends Tile {
  readonly source: string;
  readonly clipping: boolean;
}

/**
 * A round magnifier at the pointer that shows the full-resolution pixels of
 * the result around it: actual pixels, or twice the view's zoom when that is
 * larger. One tile is loaded at a time; while it loads, the pointer may move
 * on and the newest position is loaded next.
 */
export function Loupe({
  result,
  view,
  ratio,
  pointer,
  clipping,
  loadTile,
}: {
  result: RenderResult;
  view: View;
  ratio: number;
  /** The pointer in CSS pixels of the viewer canvas. */
  pointer: { x: number; y: number };
  clipping: boolean;
  loadTile: Workspace['loadTile'];
}): ReactElement | null {
  const { t } = useTranslation();
  const zoom = loupeZoom(view.zoom * ratio);
  const point = { x: (pointer.x - view.x) / view.zoom, y: (pointer.y - view.y) / view.zoom };
  const { width, height, id } = result;
  const region = useMemo(
    () => loupeRegion({ x: point.x, y: point.y }, zoom, ratio, { width, height }),
    [point.x, point.y, zoom, ratio, width, height],
  );
  const [tile, setTile] = useState<LoupeTile | null>(null);
  /** The newest request; a new object whenever anything about it changes. */
  const wantedRef = useRef<{ region: Region; clipping: boolean; source: string } | null>(null);
  const loadingRef = useRef(false);

  useEffect(() => {
    wantedRef.current = region === null ? null : { region, clipping, source: result.preview };
    const next = (): void => {
      const wanted = wantedRef.current;
      if (loadingRef.current || wanted === null) {
        return;
      }
      loadingRef.current = true;
      const { x, y, width: w, height: h } = wanted.region;
      loadTile(x, y, w, h, LOUPE_SIZE * 4, { id, lossless: true, clipping: wanted.clipping })
        .then(
          (loaded) => {
            setTile({ ...loaded, source: wanted.source, clipping: wanted.clipping });
          },
          () => undefined,
        )
        .finally(() => {
          loadingRef.current = false;
          if (wantedRef.current !== wanted) {
            next();
          }
        });
    };
    next();
  }, [region, clipping, result.preview, id, loadTile]);

  if (region === null) {
    return null;
  }
  const scale = zoom / ratio;
  const shown = tile !== null && tile.source === result.preview && tile.clipping === clipping;
  return (
    <div
      className="loupe"
      data-testid="loupe"
      aria-hidden="true"
      style={{
        width: LOUPE_SIZE,
        height: LOUPE_SIZE,
        left: pointer.x - LOUPE_SIZE / 2,
        top: pointer.y - LOUPE_SIZE / 2,
      }}
    >
      {shown ? (
        <img
          className="loupe__image"
          src={tile.image}
          alt=""
          style={{
            width: tile.width * scale,
            height: tile.height * scale,
            left: LOUPE_SIZE / 2 - (point.x - tile.x) * scale,
            top: LOUPE_SIZE / 2 - (point.y - tile.y) * scale,
          }}
        />
      ) : null}
      <span className="loupe__zoom">{t('viewer.loupeZoom', { zoom: Math.round(zoom * 100) })}</span>
    </div>
  );
}
