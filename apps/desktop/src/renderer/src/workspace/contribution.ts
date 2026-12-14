/**
 * The contribution map: where each frame of the stack is in best focus,
 * from the engine's depth map (`result.depth`). Pure functions, unit-tested.
 */

/** A depth map as the engine sends it. */
export interface DepthReply {
  readonly width: number;
  readonly height: number;
  /** Frames in the stack. */
  readonly frames: number;
  /** Base64 of little-endian 16-bit values: 0 = first frame, 65535 = last. */
  readonly data: string;
}

/** A decoded depth map. */
export interface DepthMap {
  readonly width: number;
  readonly height: number;
  readonly frames: number;
  /** Row-major values, 0 = first frame, 65535 = last frame. */
  readonly values: Uint16Array;
}

export function decodeDepth(reply: DepthReply): DepthMap {
  const binary = atob(reply.data);
  const view = new DataView(Uint8Array.from(binary, (c) => c.charCodeAt(0)).buffer);
  const values = new Uint16Array(reply.width * reply.height);
  for (let i = 0; i < values.length; i++) {
    values[i] = view.getUint16(i * 2, true);
  }
  return { width: reply.width, height: reply.height, frames: reply.frames, values };
}

/** The frame (0-based position in the stack) a depth value points to. */
export function frameOf(value: number, frames: number): number {
  return Math.round((value / 65535) * Math.max(0, frames - 1));
}

/**
 * The frame in best focus at a point of the result (`x`, `y` in result
 * pixels of a `width × height` result), or null outside of it.
 */
export function frameAt(
  map: DepthMap,
  x: number,
  y: number,
  width: number,
  height: number,
): number | null {
  const inside = x >= 0 && y >= 0 && x < width && y < height;
  const column = Math.min(map.width - 1, Math.floor((x / width) * map.width));
  const row = Math.min(map.height - 1, Math.floor((y / height) * map.height));
  const value = inside ? map.values[row * map.width + column] : undefined;
  return value === undefined ? null : frameOf(value, map.frames);
}

/** sRGB encoding of a linear value, clipped to 0..255. */
function encode(linear: number): number {
  const v = Math.min(1, Math.max(0, linear));
  return Math.round(255 * (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055));
}

/**
 * The color of a position `t` in 0..1 along the map's ramp: one blue hue
 * (OKLCH hue 255°) whose lightness falls evenly from light (first frame,
 * L 0.95) to dark (last frame, L 0.36), so the order of the frames reads
 * as an order of lightness. OKLab: B. Ottosson, "A perceptual color space
 * for image processing" (2020).
 */
export function rampColor(t: number): readonly [number, number, number] {
  const u = Math.min(1, Math.max(0, t));
  const lightness = 0.95 - 0.59 * u;
  const chroma = 0.035 + 0.17 * u - 0.085 * u * u;
  const hue = (255 * Math.PI) / 180;
  const a = chroma * Math.cos(hue);
  const b = chroma * Math.sin(hue);
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    encode(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
    encode(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
    encode(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
  ];
}

/** The ramp as a CSS gradient, for the legend. */
export function rampGradient(): string {
  const stops = [0, 0.25, 0.5, 0.75, 1].map((t) => {
    const [r, g, b] = rampColor(t);
    return `rgb(${r} ${g} ${b}) ${t * 100}%`;
  });
  return `linear-gradient(to right, ${stops.join(', ')})`;
}

/** RGBA pixels of the map: each pixel in the color of its frame. */
export function paint(map: DepthMap): Uint8ClampedArray<ArrayBuffer> {
  const last = Math.max(1, map.frames - 1);
  const palette = new Uint8ClampedArray((last + 1) * 4);
  for (let k = 0; k <= last; k++) {
    palette.set([...rampColor(k / last), 255], k * 4);
  }
  const pixels = new Uint8ClampedArray(map.values.length * 4);
  map.values.forEach((value, i) => {
    const k = frameOf(value, map.frames);
    pixels.set(palette.subarray(k * 4, k * 4 + 4), i * 4);
  });
  return pixels;
}

/** The share of the picture (0..1) where each frame is in best focus. */
export function shares(map: DepthMap): number[] {
  const counts = new Map<number, number>();
  for (const value of map.values) {
    const k = frameOf(value, map.frames);
    counts.set(k, (counts.get(k) ?? 0) + 1);
  }
  const total = Math.max(1, map.values.length);
  return Array.from({ length: map.frames }, (_, k) => (counts.get(k) ?? 0) / total);
}
