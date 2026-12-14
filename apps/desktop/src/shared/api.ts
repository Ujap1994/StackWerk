/**
 * The typed bridge between the sandboxed UI and the main process: IPC channel
 * names and the API the preload script exposes as `window.stackwerk`.
 */
import type { EngineStatus } from './engine';
import type { Language } from './i18n';
import type { OpenedProject, Project, Recovery } from './project';
import type { Settings, SettingsPatch } from './settings';

export const IPC = {
  appInfo: 'app:info',
  openExternal: 'app:open-external',
  menuAction: 'app:menu-action',
  settingsGet: 'settings:get',
  settingsSet: 'settings:set',
  settingsChanged: 'settings:changed',
  engineStatus: 'engine:status',
  engineStatusChanged: 'engine:status-changed',
  engineRequestPort: 'engine:request-port',
  enginePort: 'engine:port',
  testCrashEngine: 'test:crash-engine',
  filesOpen: 'files:open',
  filesSaveAs: 'files:save-as',
  projectOpen: 'project:open',
  projectSave: 'project:save',
  projectConfirm: 'project:confirm',
  projectAutosave: 'project:autosave',
  projectRecovery: 'project:recovery',
  projectState: 'project:state',
  projectClose: 'project:close',
  projectOpenPath: 'project:open-path',
  logWrite: 'log:write',
} as const;

/** `window.postMessage` type that carries the engine MessagePort to the page. */
export const ENGINE_PORT_MESSAGE = 'stackwerk:engine-port';

/** Actions the native menu asks the UI to perform. */
export const MENU_ACTIONS = [
  'about',
  'settings',
  'disclaimer',
  'newProject',
  'openProject',
  'saveProject',
  'saveProjectAs',
  // The window is asked to close while the project has unsaved changes.
  'close',
] as const;
export type MenuAction = (typeof MENU_ACTIONS)[number];

export function isMenuAction(value: unknown): value is MenuAction {
  return MENU_ACTIONS.includes(value as MenuAction);
}

/** Facts about the running app (About dialog). */
/** What the open dialog asks for. */
export type OpenKind = 'files' | 'folder';

export function isOpenKind(value: unknown): value is OpenKind {
  return value === 'files' || value === 'folder';
}

/** Output formats offered by the save dialog. */
export const SAVE_EXTENSIONS = ['tif', 'png', 'jpg', 'dng'] as const;
export type SaveExtension = (typeof SAVE_EXTENSIONS)[number];

export function isSaveExtension(value: unknown): value is SaveExtension {
  return SAVE_EXTENSIONS.includes(value as SaveExtension);
}

/** The answer to "save the changes first?". */
export type DiscardChoice = 'save' | 'discard' | 'cancel';

/** What the window shows about the project. */
export interface ProjectState {
  /** The project's name; `null` for a new, unsaved project. */
  readonly name: string | null;
  /** Unsaved changes. */
  readonly dirty: boolean;
}

export function isProjectState(value: unknown): value is ProjectState {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  const { name, dirty } = value as Record<string, unknown>;
  return (name === null || typeof name === 'string') && typeof dirty === 'boolean';
}

export type LogLevel = 'info' | 'warn' | 'error';

export function isLogLevel(value: unknown): value is LogLevel {
  return value === 'info' || value === 'warn' || value === 'error';
}

export interface AppInfo {
  readonly name: string;
  readonly version: string;
  readonly electron: string;
  readonly chrome: string;
  readonly node: string;
  readonly platform: string;
  readonly arch: string;
  readonly packaged: boolean;
  /** The computer's memory in bytes. */
  readonly memory: number;
  /** `true` when automated tests enabled the test hooks. */
  readonly testHooks: boolean;
}

/** Stored settings plus the languages they resolve to. */
export interface SettingsSnapshot {
  readonly settings: Settings;
  /** The language the UI shows. */
  readonly language: Language;
  /** The operating system's language (for "System default"). */
  readonly systemLanguage: Language;
}

export type Unsubscribe = () => void;

export interface StackWerkApi {
  readonly app: {
    info(): Promise<AppInfo>;
    /** Opens one of the project's web pages in the default browser. */
    openExternal(url: string): void;
    onMenuAction(listener: (action: MenuAction) => void): Unsubscribe;
  };
  readonly settings: {
    get(): Promise<SettingsSnapshot>;
    set(patch: SettingsPatch): Promise<SettingsSnapshot>;
    onChanged(listener: (snapshot: SettingsSnapshot) => void): Unsubscribe;
  };
  readonly files: {
    /** Asks for image files (several) or one folder; empty if cancelled. */
    open(kind: OpenKind): Promise<string[]>;
    /** Asks where to save; `null` if cancelled. */
    saveAs(defaultPath: string, extension: SaveExtension): Promise<string | null>;
    /** The path of a dropped file. */
    pathFor(file: File): string;
  };
  readonly project: {
    /**
     * Opens a project: the file at `path`, or one the user chooses; `null`
     * if cancelled. Rejects if the file is no project.
     */
    open(path?: string): Promise<OpenedProject | null>;
    /**
     * Saves to `path`, or to a file the user chooses when `path` is `null`;
     * the path, or `null` if cancelled.
     */
    save(project: Project, path: string | null): Promise<string | null>;
    /** Asks whether to save the changes of project `name` first. */
    confirmDiscard(name: string | null): Promise<DiscardChoice>;
    /** Keeps a recovery copy of an unsaved session, or removes it (`null`). */
    autosave(recovery: Recovery | null): void;
    /** The recovery copy left by a session that did not end cleanly. */
    recovery(): Promise<(Recovery & { readonly missing: readonly string[] }) | null>;
    /** Shows the project's name and unsaved changes in the window. */
    setState(state: ProjectState): void;
    /** Closes the window after unsaved changes were handled. */
    close(): void;
    /** A project chosen in the Open Recent menu. */
    onOpenPath(listener: (path: string) => void): Unsubscribe;
  };
  /** Writes a line to the log file. */
  log(level: LogLevel, message: string): void;
  readonly engine: {
    status(): Promise<EngineStatus>;
    onStatus(listener: (status: EngineStatus) => void): Unsubscribe;
    /** Asks for a MessagePort to the engine; it arrives as a window message. */
    requestPort(): void;
    /** Test hook (only with STACKWERK_TEST_HOOKS=1): crashes the engine process. */
    crashForTest(): void;
  };
}
