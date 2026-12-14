import { SAVE_EXTENSIONS, type SaveExtension } from './api';
import { COMMANDS, isShortcut, type CommandId } from './commands';
import { LANGUAGE_SETTINGS, type LanguageSetting } from './i18n';

/** Color themes; `system` follows the operating system. */
export const THEME_SETTINGS = ['dark', 'light', 'system'] as const;
export type ThemeSetting = (typeof THEME_SETTINGS)[number];

/** Output color spaces. */
export const COLOR_SPACES = [
  'srgb',
  'display-p3',
  'adobe-rgb-compatible',
  'prophoto',
  'linear-rec2020',
] as const;
export type ColorSpaceName = (typeof COLOR_SPACES)[number];

export const BIT_DEPTHS = [8, 16, 32] as const;
export type BitDepth = (typeof BIT_DEPTHS)[number];

/** What the export dialog offers first: the choices of the last export. */
export interface ExportDefaults {
  readonly extension: SaveExtension;
  readonly depth: BitDepth;
  readonly colorSpace: ColorSpaceName;
  readonly stripPersonal: boolean;
}

/** Memory budgets the user can choose, in GiB. */
export const MEMORY_RANGE = { min: 1, max: 256 } as const;

/** Widths of the side panels in CSS pixels. */
export interface PanelWidths {
  readonly filmstrip: number;
  readonly inspector: number;
}

/** The widths each side panel may have, and its default. */
export const PANEL_RANGE: Readonly<Record<keyof PanelWidths, { min: number; max: number }>> = {
  filmstrip: { min: 200, max: 520 },
  inspector: { min: 260, max: 520 },
};

export const DEFAULT_PANELS: PanelWidths = { filmstrip: 280, inspector: 300 };

/** Accent colors of the interface. */
export const ACCENTS = ['amber', 'blue', 'green', 'violet', 'rose'] as const;
export type Accent = (typeof ACCENTS)[number];

/** Settings that are stored in the user profile. */
export interface Settings {
  /** UI language; `system` follows the operating system. */
  readonly language: LanguageSetting;
  /** Color theme (dark by default). */
  readonly theme: ThemeSetting;
  /** Accent color. */
  readonly accent: Accent;
  /** Memory the engine may use in GiB; `null`: a quarter of the computer's. */
  readonly memoryGb: number | null;
  /** Folder for the frame cache; `null`: the system's temporary folder. */
  readonly scratchFolder: string | null;
  readonly exportDefaults: ExportDefaults;
  /** Widths of the filmstrip and the inspector. */
  readonly panels: PanelWidths;
  /** Project files opened or saved last, newest first. */
  readonly recentProjects: readonly string[];
  /** Keyboard shortcuts changed by the user (`null`: none). */
  readonly shortcuts: Readonly<Partial<Record<CommandId, string | null>>>;
  /** `true` once the user acknowledged the pre-release notice on first start. */
  readonly disclaimerAcknowledged: boolean;
}

export type SettingsPatch = Partial<Settings>;

export const DEFAULT_SETTINGS: Settings = {
  language: 'system',
  theme: 'dark',
  accent: 'amber',
  memoryGb: null,
  scratchFolder: null,
  exportDefaults: { extension: 'tif', depth: 16, colorSpace: 'srgb', stripPersonal: false },
  panels: DEFAULT_PANELS,
  recentProjects: [],
  shortcuts: {},
  disclaimerAcknowledged: false,
};

/** Whether `value` is one of `options`. */
function isOneOf<T extends string>(options: readonly T[], value: unknown): value is T {
  return options.includes(value as T);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function exportDefaults(value: unknown): ExportDefaults | undefined {
  if (
    isRecord(value) &&
    isOneOf(SAVE_EXTENSIONS, value['extension']) &&
    BIT_DEPTHS.includes(value['depth'] as BitDepth) &&
    isOneOf(COLOR_SPACES, value['colorSpace']) &&
    typeof value['stripPersonal'] === 'boolean'
  ) {
    return {
      extension: value['extension'],
      depth: value['depth'] as BitDepth,
      colorSpace: value['colorSpace'],
      stripPersonal: value['stripPersonal'],
    };
  }
  return undefined;
}

/** Recent projects kept at most. */
export const RECENT_LIMIT = 10;

/** `paths` with `path` first, without repeats, at most [`RECENT_LIMIT`] long. */
export function withRecent(paths: readonly string[], path: string): string[] {
  return [path, ...paths.filter((p) => p !== path)].slice(0, RECENT_LIMIT);
}

/** A list of project paths. */
function recent(value: unknown): string[] | undefined {
  return Array.isArray(value) && value.every((p) => typeof p === 'string' && p !== '')
    ? (value as string[]).slice(0, RECENT_LIMIT)
    : undefined;
}

/** Changed shortcuts: known commands with a shortcut or `null`; others dropped. */
function shortcuts(value: unknown): Partial<Record<CommandId, string | null>> | undefined {
  if (!isRecord(value)) {
    return undefined;
  }
  const changes: Partial<Record<CommandId, string | null>> = {};
  for (const id of COMMANDS) {
    const shortcut = value[id];
    if (shortcut === null || isShortcut(shortcut)) {
      changes[id] = shortcut;
    }
  }
  return changes;
}

/** Panel widths within their ranges. */
function panels(value: unknown): PanelWidths | undefined {
  if (!isRecord(value)) {
    return undefined;
  }
  const width = (key: keyof PanelWidths): number | undefined => {
    const found = value[key];
    const range = PANEL_RANGE[key];
    return typeof found === 'number' && found >= range.min && found <= range.max
      ? Math.round(found)
      : undefined;
  };
  const filmstrip = width('filmstrip');
  const inspector = width('inspector');
  return filmstrip === undefined || inspector === undefined ? undefined : { filmstrip, inspector };
}

/** A memory budget in GiB within the range, or `null` (automatic). */
function memoryGb(value: unknown): number | null | undefined {
  if (value === null) {
    return null;
  }
  return typeof value === 'number' && value >= MEMORY_RANGE.min && value <= MEMORY_RANGE.max
    ? value
    : undefined;
}

/** A folder path, or `null` (the system's temporary folder). */
function folder(value: unknown): string | null | undefined {
  if (value === null) {
    return null;
  }
  return typeof value === 'string' && value.length > 0 ? value : undefined;
}

/**
 * Reads a settings patch from untrusted input (the renderer or a settings
 * file): unknown keys and invalid values are dropped.
 */
export function parseSettingsPatch(value: unknown): SettingsPatch {
  if (!isRecord(value)) {
    return {};
  }
  const patch: { -readonly [K in keyof Settings]?: Settings[K] } = {};
  if (isOneOf(LANGUAGE_SETTINGS, value['language'])) {
    patch.language = value['language'];
  }
  if (isOneOf(THEME_SETTINGS, value['theme'])) {
    patch.theme = value['theme'];
  }
  if (isOneOf(ACCENTS, value['accent'])) {
    patch.accent = value['accent'];
  }
  const memory = memoryGb(value['memoryGb']);
  if (memory !== undefined) {
    patch.memoryGb = memory;
  }
  const scratch = folder(value['scratchFolder']);
  if (scratch !== undefined) {
    patch.scratchFolder = scratch;
  }
  const defaults = exportDefaults(value['exportDefaults']);
  if (defaults !== undefined) {
    patch.exportDefaults = defaults;
  }
  const projects = recent(value['recentProjects']);
  if (projects !== undefined) {
    patch.recentProjects = projects;
  }
  const keys = shortcuts(value['shortcuts']);
  if (keys !== undefined) {
    patch.shortcuts = keys;
  }
  const widths = panels(value['panels']);
  if (widths !== undefined) {
    patch.panels = widths;
  }
  if (typeof value['disclaimerAcknowledged'] === 'boolean') {
    patch.disclaimerAcknowledged = value['disclaimerAcknowledged'];
  }
  return patch;
}

/** Settings read from a stored file; missing or invalid values get defaults. */
export function settingsFrom(value: unknown): Settings {
  return { ...DEFAULT_SETTINGS, ...parseSettingsPatch(value) };
}
