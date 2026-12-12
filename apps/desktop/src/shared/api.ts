/**
 * The typed bridge between the sandboxed UI and the main process: IPC channel
 * names and the API the preload script exposes as `window.stackwerk`.
 */
import type { EngineStatus } from './engine';
import type { Language } from './i18n';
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
} as const;

/** `window.postMessage` type that carries the engine MessagePort to the page. */
export const ENGINE_PORT_MESSAGE = 'stackwerk:engine-port';

/** Actions the native menu asks the UI to perform. */
export const MENU_ACTIONS = ['about', 'settings', 'disclaimer'] as const;
export type MenuAction = (typeof MENU_ACTIONS)[number];

export function isMenuAction(value: unknown): value is MenuAction {
  return MENU_ACTIONS.includes(value as MenuAction);
}

/** Facts about the running app (About dialog). */
export interface AppInfo {
  readonly name: string;
  readonly version: string;
  readonly electron: string;
  readonly chrome: string;
  readonly node: string;
  readonly platform: string;
  readonly arch: string;
  readonly packaged: boolean;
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
  readonly engine: {
    status(): Promise<EngineStatus>;
    onStatus(listener: (status: EngineStatus) => void): Unsubscribe;
    /** Asks for a MessagePort to the engine; it arrives as a window message. */
    requestPort(): void;
    /** Test hook (only with STACKWERK_TEST_HOOKS=1): crashes the engine process. */
    crashForTest(): void;
  };
}
