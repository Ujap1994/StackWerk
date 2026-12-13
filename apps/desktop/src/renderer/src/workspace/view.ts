/**
 * Geometry of the viewer: an image of `width × height` pixels shown at
 * `zoom` (1 = 100 %) and shifted by `x`, `y` screen pixels inside a
 * viewport. Pure functions, unit-tested.
 */

export interface View {
  readonly zoom: number;
  readonly x: number;
  readonly y: number;
}

export interface Size {
  readonly width: number;
  readonly height: number;
}

export const MIN_ZOOM = 0.02;
export const MAX_ZOOM = 8;

/** The view that shows the whole image centered. */
export function fit(image: Size, viewport: Size): View {
  const zoom = Math.min(viewport.width / image.width, viewport.height / image.height, 1);
  return {
    zoom,
    x: (viewport.width - image.width * zoom) / 2,
    y: (viewport.height - image.height * zoom) / 2,
  };
}

/** Zooms to `zoom` keeping the image point under `anchor` (screen pixels) in place. */
export function zoomTo(view: View, zoom: number, anchor: { x: number; y: number }): View {
  const next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
  const ratio = next / view.zoom;
  return {
    zoom: next,
    x: anchor.x - (anchor.x - view.x) * ratio,
    y: anchor.y - (anchor.y - view.y) * ratio,
  };
}

/** The part of the image inside the viewport, in image pixels (integers), or null if none. */
export function visibleRegion(
  view: View,
  image: Size,
  viewport: Size,
): { x: number; y: number; width: number; height: number } | null {
  const left = Math.max(0, Math.floor(-view.x / view.zoom));
  const top = Math.max(0, Math.floor(-view.y / view.zoom));
  const right = Math.min(image.width, Math.ceil((viewport.width - view.x) / view.zoom));
  const bottom = Math.min(image.height, Math.ceil((viewport.height - view.y) / view.zoom));
  if (right <= left || bottom <= top) {
    return null;
  }
  return { x: left, y: top, width: right - left, height: bottom - top };
}
