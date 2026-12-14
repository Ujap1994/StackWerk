/**
 * The state of a stacking session: imported frames, running jobs, the last
 * result and the fusion settings. Pure functions only, so every transition
 * is unit-tested.
 */
import type { JobStage } from '@shared/engine';

export const PRESETS = ['insects', 'minerals', 'flowers', 'product'] as const;
export type Preset = (typeof PRESETS)[number];
export const METHODS = ['pyramid', 'depthmap', 'weighted'] as const;
export type Method = (typeof METHODS)[number];

/** The method each preset uses (crates/stackwerk-fuse/src/preset.rs). */
export const PRESET_METHOD: Record<Preset, Method> = {
  insects: 'pyramid',
  minerals: 'depthmap',
  flowers: 'weighted',
  product: 'depthmap',
};

export interface Frame {
  readonly path: string;
  readonly name: string;
  readonly width: number;
  readonly height: number;
  readonly format: string;
  readonly focusDistance: number | null;
  /** How much detail is in focus (engine units, comparable within a stack). */
  readonly sharpness: number;
  readonly thumbnail: string;
  readonly included: boolean;
}

export interface Progress {
  readonly stage: JobStage;
  readonly done: number;
  readonly total: number;
}

export interface FusionChoice {
  readonly preset: Preset | null;
  readonly method: Method;
}

export interface RenderResult {
  readonly width: number;
  readonly height: number;
  readonly method: Method;
  readonly preview: string;
  /** Frames the alignment flagged (file names). */
  readonly flagged: readonly string[];
  /** The fusion settings it shows. */
  readonly fusion: FusionChoice;
  /**
   * The full-resolution result. A quick preview from reduced frames has no
   * detail to zoom into and cannot be exported.
   */
  readonly full: boolean;
}

export interface WorkspaceState {
  readonly frames: readonly Frame[];
  readonly selected: number;
  readonly importing: Progress | null;
  readonly rendering: Progress | null;
  readonly result: RenderResult | null;
  readonly fusion: FusionChoice;
  readonly error: string | null;
  readonly notice: string | null;
}

export const INITIAL_STATE: WorkspaceState = {
  frames: [],
  selected: 0,
  importing: null,
  rendering: null,
  result: null,
  fusion: { preset: 'insects', method: 'pyramid' },
  error: null,
  notice: null,
};

export type Action =
  | { readonly type: 'importStarted' }
  | { readonly type: 'importProgress'; readonly progress: Progress }
  | { readonly type: 'imported'; readonly frames: readonly Omit<Frame, 'included'>[] }
  | { readonly type: 'renderStarted' }
  | { readonly type: 'renderProgress'; readonly progress: Progress }
  | { readonly type: 'rendered'; readonly result: RenderResult }
  | { readonly type: 'previewed'; readonly result: RenderResult }
  | { readonly type: 'failed'; readonly message: string }
  | { readonly type: 'cancelled' }
  | { readonly type: 'notice'; readonly message: string | null }
  | { readonly type: 'select'; readonly index: number }
  | { readonly type: 'toggle'; readonly index: number }
  | { readonly type: 'move'; readonly index: number; readonly by: -1 | 1 }
  | { readonly type: 'clear' }
  | { readonly type: 'preset'; readonly preset: Preset }
  | { readonly type: 'method'; readonly method: Method }
  | { readonly type: 'dismiss' };

function clamp(index: number, length: number): number {
  return Math.max(0, Math.min(index, length - 1));
}

export function reduce(state: WorkspaceState, action: Action): WorkspaceState {
  switch (action.type) {
    case 'importStarted':
      return { ...state, importing: { stage: 'import', done: 0, total: 0 }, error: null };
    case 'importProgress':
      return { ...state, importing: action.progress };
    case 'imported': {
      const known = new Set(state.frames.map((f) => f.path));
      const added = action.frames
        .filter((f) => !known.has(f.path))
        .map((f) => ({ ...f, included: true }));
      // New frames make an older result stale.
      const result = added.length > 0 ? null : state.result;
      return { ...state, frames: [...state.frames, ...added], importing: null, result };
    }
    case 'renderStarted':
      return {
        ...state,
        rendering: { stage: 'order', done: 0, total: 0 },
        // The engine frees the last full result while it renders a new one.
        result: state.result === null ? null : { ...state.result, full: false },
        error: null,
        notice: null,
      };
    case 'renderProgress':
      return { ...state, rendering: action.progress };
    case 'rendered':
      return { ...state, rendering: null, result: action.result };
    case 'previewed':
      return { ...state, result: action.result };
    case 'failed':
      return { ...state, importing: null, rendering: null, error: action.message };
    case 'cancelled':
      return { ...state, importing: null, rendering: null };
    case 'notice':
      return { ...state, notice: action.message };
    case 'select':
      return { ...state, selected: clamp(action.index, state.frames.length) };
    case 'toggle':
      return {
        ...state,
        result: null,
        frames: state.frames.map((f, i) =>
          i === action.index ? { ...f, included: !f.included } : f,
        ),
      };
    case 'move': {
      const target = action.index + action.by;
      if (target < 0 || target >= state.frames.length) {
        return state;
      }
      const frames = [...state.frames];
      frames.splice(target, 0, ...frames.splice(action.index, 1));
      return { ...state, frames, selected: target, result: null };
    }
    case 'clear':
      return { ...INITIAL_STATE, fusion: state.fusion };
    case 'preset':
      return { ...state, fusion: { preset: action.preset, method: PRESET_METHOD[action.preset] } };
    case 'method':
      return { ...state, fusion: { preset: null, method: action.method } };
    case 'dismiss':
      return { ...state, error: null, notice: null };
  }
}

/** Whether two fusion choices are the same. */
export function sameFusion(a: FusionChoice, b: FusionChoice): boolean {
  return a.preset === b.preset && a.method === b.method;
}

/** The engine parameters of a fusion choice. */
export function fusionParams(fusion: FusionChoice): Record<string, string> {
  return fusion.preset === null
    ? { method: fusion.method }
    : { method: fusion.method, preset: fusion.preset };
}

/** The paths that go into a render, in filmstrip order. */
export function includedPaths(state: WorkspaceState): string[] {
  return state.frames.filter((f) => f.included).map((f) => f.path);
}

/** Where a result goes by default: next to the first frame. */
export function defaultExportPath(frames: readonly Frame[], extension: string): string {
  const first = frames.find((f) => f.included) ?? frames[0];
  if (first === undefined) {
    return `stacked.${extension}`;
  }
  const cut = Math.max(first.path.lastIndexOf('/'), first.path.lastIndexOf('\\'));
  const directory = first.path.slice(0, cut + 1);
  const dot = first.name.lastIndexOf('.');
  const stem = dot > 0 ? first.name.slice(0, dot) : first.name;
  return `${directory}${stem}-stacked.${extension}`;
}

/** A frame's sharpness relative to the sharpest of `frames` (0..1). */
export function relativeTo(frames: readonly Frame[]): (frame: Frame) => number {
  const best = Math.max(0, ...frames.map((f) => f.sharpness));
  return (frame) => (best > 0 ? frame.sharpness / best : 0);
}

/** The frames of the stack (the included ones) with their filmstrip positions. */
export function stackFrames(frames: readonly Frame[]): { position: number; name: string }[] {
  return frames.flatMap((f, position) => (f.included ? [{ position, name: f.name }] : []));
}

/** 0..1 for a progress bar (0 while the total is unknown). */
export function fraction(progress: Progress): number {
  return progress.total > 0 ? Math.min(1, progress.done / progress.total) : 0;
}
