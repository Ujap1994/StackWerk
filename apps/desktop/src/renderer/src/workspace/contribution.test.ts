import { describe, expect, it } from 'vitest';

import {
  decodeDepth,
  frameAt,
  frameOf,
  paint,
  rampColor,
  rampGradient,
  shares,
  type DepthMap,
} from './contribution';

/** Base64 of little-endian 16-bit values. */
function encode(values: number[]): string {
  const bytes = new Uint8Array(values.length * 2);
  const view = new DataView(bytes.buffer);
  values.forEach((v, i) => {
    view.setUint16(i * 2, v, true);
  });
  return btoa(String.fromCharCode(...bytes));
}

/** OKLab lightness of an sRGB color (for the ramp's order). */
function lightness([r, g, b]: readonly [number, number, number]): number {
  const linear = (c: number): number => {
    const v = c / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  const [lr, lg, lb] = [linear(r), linear(g), linear(b)];
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  return 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
}

describe('contribution map', () => {
  // 3 × 2 pixels of a stack of 3 frames.
  const map: DepthMap = decodeDepth({
    width: 3,
    height: 2,
    frames: 3,
    data: encode([0, 32768, 65535, 0, 0, 65535]),
  });

  it('decodes the engine depth map', () => {
    expect(map.width).toBe(3);
    expect(Array.from(map.values)).toEqual([0, 32768, 65535, 0, 0, 65535]);
  });

  it('finds the frame at a point of the result', () => {
    expect(frameOf(32768, 3)).toBe(1);
    expect(frameOf(65535, 1)).toBe(0);
    // A 300 × 200 result: each map pixel covers 100 × 100 result pixels.
    expect(frameAt(map, 150, 50, 300, 200)).toBe(1);
    expect(frameAt(map, 299, 199, 300, 200)).toBe(2);
    expect(frameAt(map, 0, 150, 300, 200)).toBe(0);
    for (const [x, y] of [
      [-1, 0],
      [0, -1],
      [300, 0],
      [0, 200],
    ] as const) {
      expect(frameAt(map, x, y, 300, 200)).toBeNull();
    }
  });

  it('colors frames from light to dark in one hue', () => {
    const steps = [0, 0.25, 0.5, 0.75, 1].map((t) => rampColor(t));
    const lights = steps.map(lightness);
    for (let i = 1; i < lights.length; i++) {
      expect(lights[i]!).toBeLessThan(lights[i - 1]!);
    }
    expect(lights[0]!).toBeCloseTo(0.95, 2);
    expect(lights[4]!).toBeCloseTo(0.36, 2);
    // Blue throughout: blue is the strongest channel.
    for (const [r, g, b] of steps) {
      expect(b).toBeGreaterThan(Math.max(r, g));
    }
    expect(rampColor(-1)).toEqual(rampColor(0));
    expect(rampColor(2)).toEqual(rampColor(1));
    expect(rampGradient()).toMatch(/^linear-gradient\(to right, rgb\(\d+ \d+ \d+\) 0%, .* 100%\)$/);
  });

  it('paints every pixel in the color of its frame', () => {
    const pixels = paint(map);
    expect(pixels).toHaveLength(3 * 2 * 4);
    expect(Array.from(pixels.slice(0, 4))).toEqual([...rampColor(0), 255]);
    expect(Array.from(pixels.slice(4, 8))).toEqual([...rampColor(0.5), 255]);
    expect(Array.from(pixels.slice(8, 12))).toEqual([...rampColor(1), 255]);
    // A single frame is the first color everywhere.
    const single = paint({ ...map, frames: 1 });
    expect(Array.from(single.slice(8, 12))).toEqual([...rampColor(0), 255]);
  });

  it('measures the share of each frame', () => {
    expect(shares(map)).toEqual([3 / 6, 1 / 6, 2 / 6]);
    // A frame that is nowhere in best focus has no share.
    expect(shares({ ...map, frames: 4 })).toEqual([3 / 6, 0, 1 / 6, 2 / 6]);
  });
});
