import { describe, expect, it } from 'vitest';

import { fit, MAX_ZOOM, MIN_ZOOM, visibleRegion, zoomTo } from './view';

describe('viewer geometry', () => {
  it('fits and centers images', () => {
    expect(fit({ width: 2000, height: 1000 }, { width: 1000, height: 1000 })).toEqual({
      zoom: 0.5,
      x: 0,
      y: 250,
    });
    // Small images are not enlarged.
    expect(fit({ width: 100, height: 50 }, { width: 1000, height: 500 })).toEqual({
      zoom: 1,
      x: 450,
      y: 225,
    });
  });

  it('zooms around an anchor within limits', () => {
    const view = zoomTo({ zoom: 1, x: 0, y: 0 }, 2, { x: 100, y: 50 });
    expect(view).toEqual({ zoom: 2, x: -100, y: -50 });
    expect(zoomTo(view, 100, { x: 0, y: 0 }).zoom).toBe(MAX_ZOOM);
    expect(zoomTo(view, 0, { x: 0, y: 0 }).zoom).toBe(MIN_ZOOM);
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
});
