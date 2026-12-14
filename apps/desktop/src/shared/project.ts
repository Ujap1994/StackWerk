/**
 * StackWerk projects (`.stackwerk` files): the frames of a stack in their
 * order with what is left out, the fusion setting and the selected frame.
 * Results are not stored; they are rendered again from the frames.
 *
 * In the file, frame paths are relative to the project's folder (with `/`
 * on every system), so a project can move together with its frames.
 */
import { METHODS, PRESETS, type FusionChoice, type Method, type Preset } from './fusion';

export const PROJECT_EXTENSION = 'stackwerk';
/** What the file says it is, and its version. */
export const PROJECT_FORMAT = 'stackwerk-project';
export const PROJECT_VERSION = 1;

export interface ProjectFrame {
  readonly path: string;
  readonly included: boolean;
}

export interface Project {
  readonly frames: readonly ProjectFrame[];
  readonly fusion: FusionChoice;
  /** The selected frame (its position in `frames`). */
  readonly selected: number;
}

/** A project as written to a file. */
export interface ProjectFile extends Project {
  readonly format: typeof PROJECT_FORMAT;
  readonly version: typeof PROJECT_VERSION;
}

/** A project opened from a file. */
export interface OpenedProject {
  readonly path: string;
  /** Frame paths made absolute. */
  readonly project: Project;
  /** Frames that are not there (absolute paths). */
  readonly missing: readonly string[];
}

/** An unsaved session kept for crash recovery. */
export interface Recovery {
  /** The project file it belongs to, if it was saved before. */
  readonly path: string | null;
  readonly project: Project;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function frame(value: unknown): ProjectFrame | null {
  return isRecord(value) &&
    typeof value['path'] === 'string' &&
    value['path'] !== '' &&
    typeof value['included'] === 'boolean'
    ? { path: value['path'], included: value['included'] }
    : null;
}

function fusion(value: unknown): FusionChoice | null {
  if (!isRecord(value) || !METHODS.includes(value['method'] as Method)) {
    return null;
  }
  const preset = value['preset'];
  if (preset !== null && !PRESETS.includes(preset as Preset)) {
    return null;
  }
  return { preset: preset as Preset | null, method: value['method'] as Method };
}

/**
 * Reads a project from untrusted data (a file): `null` unless it is a
 * project of a version this StackWerk knows, with valid frames and fusion.
 */
export function parseProject(value: unknown): Project | null {
  if (
    !isRecord(value) ||
    value['format'] !== PROJECT_FORMAT ||
    value['version'] !== PROJECT_VERSION ||
    !Array.isArray(value['frames'])
  ) {
    return null;
  }
  const frames = value['frames'].map(frame);
  const choice = fusion(value['fusion']);
  const selected = value['selected'];
  if (frames.includes(null) || choice === null || typeof selected !== 'number') {
    return null;
  }
  const valid = frames.filter((f) => f !== null);
  return {
    frames: valid,
    fusion: choice,
    selected: Math.max(0, Math.min(Math.trunc(selected), valid.length - 1)),
  };
}

/** A project the UI sent (no file header), checked like a file. */
export function parseSession(value: unknown): Project | null {
  return typeof value === 'object' && value !== null
    ? parseProject({ ...value, format: PROJECT_FORMAT, version: PROJECT_VERSION })
    : null;
}

/** The file content of a project. */
export function projectFile(project: Project): ProjectFile {
  return { format: PROJECT_FORMAT, version: PROJECT_VERSION, ...project };
}

/** The name of a project file without folder and extension. */
export function projectName(path: string): string {
  const name = path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
  return name.endsWith(`.${PROJECT_EXTENSION}`)
    ? name.slice(0, -PROJECT_EXTENSION.length - 1)
    : name;
}
