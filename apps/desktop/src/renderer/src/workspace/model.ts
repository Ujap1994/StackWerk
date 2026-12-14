/**
 * The state of a stacking session: imported frames, running jobs, the last
 * result and the fusion settings. Pure functions only, so every transition
 * is unit-tested.
 */
import type { JobStage } from '@shared/engine';
import { PRESET_METHOD, type FusionChoice, type Method, type Preset } from '@shared/fusion';
import type { Project } from '@shared/project';

export {
  METHODS,
  PRESET_METHOD,
  PRESETS,
  type FusionChoice,
  type Method,
  type Preset,
} from '@shared/fusion';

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

export interface RenderResult {
  /** The engine's id of a full result; null for a quick preview. */
  readonly id: number | null;
  /** The frames it was made from, in stack order. */
  readonly paths: readonly string[];
  /** When it was made (milliseconds since 1970). */
  readonly time: number;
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

/** A full result the engine keeps. */
export type KeptResult = RenderResult & { readonly id: number };

export interface WorkspaceState {
  readonly frames: readonly Frame[];
  readonly selected: number;
  readonly importing: Progress | null;
  readonly rendering: Progress | null;
  /** The result shown in the viewer. */
  readonly result: RenderResult | null;
  /** The full results the engine keeps, oldest first. */
  readonly history: readonly KeptResult[];
  readonly fusion: FusionChoice;
  readonly error: string | null;
  readonly notice: string | null;
  /** The project as last opened or saved (see [`projectKey`]); '' for a new one. */
  readonly savedProject: string;
}

export const INITIAL_STATE: WorkspaceState = {
  frames: [],
  selected: 0,
  importing: null,
  rendering: null,
  result: null,
  history: [],
  fusion: { preset: 'insects', method: 'pyramid' },
  error: null,
  notice: null,
  savedProject: '',
};

export type Action =
  | { readonly type: 'importStarted' }
  | { readonly type: 'importProgress'; readonly progress: Progress }
  | { readonly type: 'imported'; readonly frames: readonly Omit<Frame, 'included'>[] }
  | { readonly type: 'renderStarted' }
  | { readonly type: 'renderProgress'; readonly progress: Progress }
  | { readonly type: 'rendered'; readonly result: KeptResult; readonly kept: readonly number[] }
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
  | { readonly type: 'dismiss' }
  | { readonly type: 'show'; readonly id: number }
  /** Shows the result before (-1) or after (1) the shown one. */
  | { readonly type: 'step'; readonly by: -1 | 1 }
  | { readonly type: 'forgotten'; readonly kept: readonly number[] }
  /** Frames, fusion and selection of a project; `clean` when it is as saved. */
  | { readonly type: 'restore'; readonly project: Project; readonly clean: boolean }
  /** The project `key` (see [`projectKey`]) was saved. */
  | { readonly type: 'saved'; readonly key: string };

function clamp(index: number, length: number): number {
  return Math.max(0, Math.min(index, length - 1));
}

/** The results whose ids are in `kept`. */
function keep(history: readonly KeptResult[], kept: readonly number[]): KeptResult[] {
  return history.filter((r) => kept.includes(r.id));
}

/**
 * After a render ends without a result: the shown result can be zoomed and
 * exported again if the engine still keeps it.
 */
function restore(state: WorkspaceState): RenderResult | null {
  const kept = state.history.find((r) => r.id === state.result?.id);
  return kept ?? state.result;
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
      return { ...state, frames: [...state.frames, ...added], importing: null };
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
      return {
        ...state,
        rendering: null,
        result: action.result,
        history: [...keep(state.history, action.kept), action.result],
      };
    case 'previewed':
      return { ...state, result: action.result };
    case 'failed':
      return {
        ...state,
        importing: null,
        rendering: null,
        result: restore(state),
        error: action.message,
      };
    case 'cancelled':
      return { ...state, importing: null, rendering: null, result: restore(state) };
    case 'notice':
      return { ...state, notice: action.message };
    case 'select':
      return { ...state, selected: clamp(action.index, state.frames.length) };
    case 'toggle':
      return {
        ...state,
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
      return { ...state, frames, selected: target };
    }
    case 'clear':
      return { ...INITIAL_STATE, fusion: state.fusion };
    case 'preset':
      return { ...state, fusion: { preset: action.preset, method: PRESET_METHOD[action.preset] } };
    case 'method':
      return { ...state, fusion: { preset: null, method: action.method } };
    case 'dismiss':
      return { ...state, error: null, notice: null };
    case 'show': {
      // While a render runs, the engine has no result in memory to show.
      const shown = state.history.find((r) => r.id === action.id);
      return shown === undefined || state.rendering !== null ? state : { ...state, result: shown };
    }
    case 'restore': {
      const included = new Map(action.project.frames.map((f) => [f.path, f.included]));
      const frames = state.frames.map((f) => ({
        ...f,
        included: included.get(f.path) ?? f.included,
      }));
      const chosen = action.project.frames[action.project.selected]?.path;
      const restored = {
        ...state,
        frames,
        fusion: action.project.fusion,
        selected: Math.max(
          0,
          frames.findIndex((f) => f.path === chosen),
        ),
      };
      return {
        ...restored,
        savedProject: action.clean ? projectKey(restored) : state.savedProject,
      };
    }
    case 'saved':
      return { ...state, savedProject: action.key };
    case 'step': {
      const at = state.history.findIndex((r) => r.id === state.result?.id);
      const next = state.history[at + action.by];
      return next === undefined || state.rendering !== null ? state : { ...state, result: next };
    }
    case 'forgotten': {
      const history = keep(state.history, action.kept);
      const result =
        state.result?.id === null || history.some((r) => r.id === state.result?.id)
          ? state.result
          : (history.at(-1) ?? null);
      return { ...state, history, result };
    }
  }
}

/** The project of these frames, fusion and selection. */
export function projectOf(
  frames: readonly Frame[],
  fusion: FusionChoice,
  selected: number,
): Project {
  return { frames: frames.map(({ path, included }) => ({ path, included })), fusion, selected };
}

/** The project of a session. */
export function currentProject(state: WorkspaceState): Project {
  return projectOf(state.frames, state.fusion, state.selected);
}

/** A comparable form of the session's project. */
export function projectKey(state: WorkspaceState): string {
  return JSON.stringify(currentProject(state));
}

/** Whether the session has frames that are not saved as they are. */
export function isDirty(state: WorkspaceState): boolean {
  return state.frames.length > 0 && projectKey(state) !== state.savedProject;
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

/**
 * The frames a result was made from (its `paths`), with their filmstrip
 * positions (-1 for a frame no longer in the filmstrip, named by its path).
 */
export function resultFrames(
  frames: readonly Frame[],
  paths: readonly string[],
): { position: number; name: string }[] {
  return paths.map((path) => {
    const position = frames.findIndex((f) => f.path === path);
    return { position, name: frames[position]?.name ?? path };
  });
}

/** 0..1 for a progress bar (0 while the total is unknown). */
export function fraction(progress: Progress): number {
  return progress.total > 0 ? Math.min(1, progress.done / progress.total) : 0;
}
