/**
 * Geometry of the viewer: an image of `width × height` pixels shown at
 * `zoom` (CSS pixels per image pixel) and shifted by `x`, `y` CSS pixels
 * inside a viewport. The zoom the user sees counts screen pixels, so that
 * 100 % puts one image pixel on one screen pixel, also on high-density
 * displays: shown zoom = `zoom × ratio`, where `ratio` is the device pixel
 * ratio. Pure functions, unit-tested.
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

export interface Region {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

/** Limits of the shown zoom (screen pixels per image pixel). */
export const MIN_ZOOM = 0.02;
export const MAX_ZOOM = 16;

/** Diameter of the loupe in CSS pixels. */
export const LOUPE_SIZE = 240;

/** The zoom the user sees (1 = 100 %). */
export function shownZoom(view: View, ratio: number): number {
  return view.zoom * ratio;
}

/** The view that shows the whole image centered, at most at 100 %. */
export function fit(image: Size, viewport: Size, ratio: number): View {
  const zoom = Math.min(viewport.width / image.width, viewport.height / image.height, 1 / ratio);
  return {
    zoom,
    x: (viewport.width - image.width * zoom) / 2,
    y: (viewport.height - image.height * zoom) / 2,
  };
}

/** Zooms to the shown zoom `shown`, keeping the image point under `anchor` in place. */
export function zoomTo(
  view: View,
  shown: number,
  anchor: { x: number; y: number },
  ratio: number,
): View {
  const next = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, shown)) / ratio;
  const factor = next / view.zoom;
  return {
    zoom: next,
    x: anchor.x - (anchor.x - view.x) * factor,
    y: anchor.y - (anchor.y - view.y) * factor,
  };
}

/** A CSS length on whole screen pixels, so that 100 % stays sharp. */
export function snap(value: number, ratio: number): number {
  return Math.round(value * ratio) / ratio;
}

/** The part of the image inside the viewport, in image pixels (integers), or null if none. */
export function visibleRegion(view: View, image: Size, viewport: Size): Region | null {
  const left = Math.max(0, Math.floor(-view.x / view.zoom));
  const top = Math.max(0, Math.floor(-view.y / view.zoom));
  const right = Math.min(image.width, Math.ceil((viewport.width - view.x) / view.zoom));
  const bottom = Math.min(image.height, Math.ceil((viewport.height - view.y) / view.zoom));
  if (right <= left || bottom <= top) {
    return null;
  }
  return { x: left, y: top, width: right - left, height: bottom - top };
}

/** The loupe's zoom: actual pixels, or twice the view's zoom above 50 %. */
export function loupeZoom(shown: number): number {
  return Math.min(MAX_ZOOM, Math.max(1, shown * 2));
}

/**
 * The image region the loupe shows around the image point `point` at the
 * shown zoom `zoom`, or null when the point is outside the image.
 */
export function loupeRegion(
  point: { x: number; y: number },
  zoom: number,
  ratio: number,
  image: Size,
): Region | null {
  if (point.x < 0 || point.y < 0 || point.x >= image.width || point.y >= image.height) {
    return null;
  }
  const side = Math.ceil((LOUPE_SIZE * ratio) / zoom);
  const left = Math.floor(point.x - side / 2);
  const top = Math.floor(point.y - side / 2);
  const x = Math.max(0, left);
  const y = Math.max(0, top);
  return {
    x,
    y,
    width: Math.min(image.width, left + side) - x,
    height: Math.min(image.height, top + side) - y,
  };
}
