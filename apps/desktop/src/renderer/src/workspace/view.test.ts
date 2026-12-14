import { describe, expect, it } from 'vitest';

import {
  fit,
  loupeRegion,
  loupeZoom,
  LOUPE_SIZE,
  MAX_ZOOM,
  MIN_ZOOM,
  shownZoom,
  snap,
  visibleRegion,
  zoomTo,
} from './view';

describe('viewer geometry', () => {
  it('fits and centers images', () => {
    expect(fit({ width: 2000, height: 1000 }, { width: 1000, height: 1000 }, 1)).toEqual({
      zoom: 0.5,
      x: 0,
      y: 250,
    });
    // Small images are not enlarged beyond 100 % of the screen's pixels.
    expect(fit({ width: 100, height: 50 }, { width: 1000, height: 500 }, 1)).toEqual({
      zoom: 1,
      x: 450,
      y: 225,
    });
    const retina = fit({ width: 100, height: 50 }, { width: 1000, height: 500 }, 2);
    expect(retina).toEqual({ zoom: 0.5, x: 475, y: 237.5 });
    expect(shownZoom(retina, 2)).toBe(1);
  });

  it('zooms around an anchor within limits, counting screen pixels', () => {
    const view = zoomTo({ zoom: 1, x: 0, y: 0 }, 2, { x: 100, y: 50 }, 1);
    expect(view).toEqual({ zoom: 2, x: -100, y: -50 });
    expect(zoomTo(view, 100, { x: 0, y: 0 }, 1).zoom).toBe(MAX_ZOOM);
    expect(zoomTo(view, 0, { x: 0, y: 0 }, 1).zoom).toBe(MIN_ZOOM);
    // 100 % on a display with two screen pixels per CSS pixel.
    expect(zoomTo({ zoom: 1, x: 0, y: 0 }, 1, { x: 0, y: 0 }, 2).zoom).toBe(0.5);
    expect(zoomTo(view, 100, { x: 0, y: 0 }, 2).zoom).toBe(MAX_ZOOM / 2);
  });

  it('snaps lengths to screen pixels', () => {
    expect(snap(10.3, 1)).toBe(10);
    expect(snap(10.3, 2)).toBe(10.5);
  });

  it('finds the visible region', () => {
    const image = { width: 1000, height: 800 };
    const viewport = { width: 400, height: 300 };
    expect(visibleRegion({ zoom: 1, x: -100, y: -50 }, image, viewport)).toEqual({
      x: 100,
      y: 50,
      width: 400,
      height: 300,
    });
    expect(visibleRegion({ zoom: 0.25, x: 0, y: 0 }, image, viewport)).toEqual({
      x: 0,
      y: 0,
      width: 1000,
      height: 800,
    });
    expect(visibleRegion({ zoom: 1, x: 500, y: 0 }, image, viewport)).toBeNull();
    expect(visibleRegion({ zoom: 1, x: 0, y: 400 }, image, viewport)).toBeNull();
  });

  it('places the loupe', () => {
    expect(loupeZoom(0.2)).toBe(1);
    expect(loupeZoom(2)).toBe(4);
    expect(loupeZoom(12)).toBe(MAX_ZOOM);
    const image = { width: 1000, height: 800 };
    // At 100 % on a 2× display the loupe covers twice its size in pixels.
    expect(loupeRegion({ x: 500, y: 400 }, 1, 2, image)).toEqual({
      x: 500 - LOUPE_SIZE,
      y: 400 - LOUPE_SIZE,
      width: 2 * LOUPE_SIZE,
      height: 2 * LOUPE_SIZE,
    });
    // Near a corner it is cut at the image's edges.
    expect(loupeRegion({ x: 990, y: 5 }, 2, 1, image)).toEqual({
      x: 930,
      y: 0,
      width: 70,
      height: 65,
    });
    for (const point of [
      { x: -1, y: 0 },
      { x: 0, y: -1 },
      { x: 1000, y: 0 },
      { x: 0, y: 800 },
    ]) {
      expect(loupeRegion(point, 1, 1, image)).toBeNull();
    }
  });
});
