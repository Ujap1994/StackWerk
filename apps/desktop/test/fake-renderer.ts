/** Fakes of the preload API and the engine port for renderer tests. */
import { vi } from 'vitest';

import {
  ENGINE_PORT_MESSAGE,
  type AppInfo,
  type DiscardChoice,
  type MenuAction,
  type SettingsSnapshot,
  type StackWerkApi,
  type OpenKind,
  type SaveExtension,
} from '@shared/api';
import type { EngineInfo, EngineStatus } from '@shared/engine';
import type { OpenedProject, Project, Recovery } from '@shared/project';
import { effectiveLanguage, type Language } from '@shared/i18n';
import { DEFAULT_SETTINGS, type Settings } from '@shared/settings';

import type { MessageTarget } from '../src/renderer/src/engine-client';

export const APP_INFO: AppInfo = {
  name: 'StackWerk',
  version: '0.1.0',
  electron: '45.7.0',
  chrome: '156.0',
  node: '24.23.0',
  platform: 'linux',
  arch: 'x64',
  packaged: true,
  memory: 16 * 2 ** 30,
  testHooks: false,
};

export const ENGINE_INFO: EngineInfo = {
  name: 'StackWerk Engine',
  version: '0.1.0',
  os: 'linux',
  arch: 'x86_64',
  threads: 16,
  debug: false,
};

export function status(state: EngineStatus['state'], generation = 1): EngineStatus {
  return { state, generation, restarts: 0, info: null, error: null };
}

type Listener<T> = (value: T) => void;

/** A fake `window.stackwerk`. */
export function fakeApi(
  options: {
    settings?: Partial<Settings>;
    system?: Language;
    status?: EngineStatus;
    open?: string[];
    saveAs?: string | null;
    recovery?: (Recovery & { readonly missing: readonly string[] }) | null;
  } = {},
) {
  const system = options.system ?? 'en';
  let settings: Settings = {
    ...DEFAULT_SETTINGS,
    language: 'en',
    disclaimerAcknowledged: true,
    ...options.settings,
  };
  const snapshot = (): SettingsSnapshot => ({
    settings,
    language: effectiveLanguage(settings.language, system),
    systemLanguage: system,
  });
  let currentStatus = options.status ?? status('running');
  const menu = new Set<Listener<MenuAction>>();
  const changed = new Set<Listener<SettingsSnapshot>>();
  const statuses = new Set<Listener<EngineStatus>>();
  const openPaths = new Set<Listener<string>>();
  const subscribe =
    <T>(set: Set<Listener<T>>) =>
    (listener: Listener<T>) => {
      set.add(listener);
      return () => {
        set.delete(listener);
      };
    };
  const api = {
    app: {
      info: vi.fn(() => Promise.resolve(APP_INFO)),
      openExternal: vi.fn(),
      onMenuAction: subscribe(menu),
    },
    settings: {
      get: vi.fn(() => Promise.resolve(snapshot())),
      set: vi.fn((patch: Partial<Settings>) => {
        settings = { ...settings, ...patch };
        return Promise.resolve(snapshot());
      }),
      onChanged: subscribe(changed),
    },
    files: {
      open: vi.fn((_kind: OpenKind) => Promise.resolve(options.open ?? [])),
      saveAs: vi.fn((_path: string, _extension: SaveExtension) =>
        Promise.resolve(options.saveAs ?? null),
      ),
      pathFor: vi.fn((file: File) => `/dropped/${file.name}`),
    },
    project: {
      open: vi.fn((_path?: string) => Promise.resolve<OpenedProject | null>(null)),
      save: vi.fn((_project: Project, path: string | null) => Promise.resolve(path)),
      confirmDiscard: vi.fn((_name: string | null) => Promise.resolve<DiscardChoice>('discard')),
      autosave: vi.fn(),
      recovery: vi.fn(() => Promise.resolve(options.recovery ?? null)),
      setState: vi.fn(),
      close: vi.fn(),
      onOpenPath: subscribe(openPaths),
    },
    log: vi.fn(),
    engine: {
      status: vi.fn(() => Promise.resolve(currentStatus)),
      onStatus: subscribe(statuses),
      requestPort: vi.fn(),
      crashForTest: vi.fn(),
    },
  } satisfies StackWerkApi;
  return {
    api,
    menu: (action: MenuAction) => {
      for (const listener of menu) listener(action);
    },
    settingsChanged: (patch: Partial<Settings>) => {
      settings = { ...settings, ...patch };
      for (const listener of changed) listener(snapshot());
    },
    openPath: (path: string) => {
      for (const listener of openPaths) listener(path);
    },
    setStatus: (next: EngineStatus) => {
      currentStatus = next;
      for (const listener of statuses) listener(next);
    },
    listenerCount: () => menu.size + changed.size + statuses.size + openPaths.size,
  };
}

/** A fake window that delivers engine ports like the preload script does. */
export function fakeTarget() {
  const handlers = new Set<(event: MessageEvent) => void>();
  const target: MessageTarget = {
    addEventListener: (_type: string, handler: unknown) => {
      handlers.add(handler as (event: MessageEvent) => void);
    },
    removeEventListener: (_type: string, handler: unknown) => {
      handlers.delete(handler as (event: MessageEvent) => void);
    },
  } as MessageTarget;
  return {
    target,
    handlerCount: () => handlers.size,
    post: (data: unknown, ports: unknown[] = []) => {
      for (const handler of handlers) handler({ data, ports } as unknown as MessageEvent);
    },
    deliverPort: (port: FakePort) => {
      for (const handler of handlers) {
        handler({ data: { type: ENGINE_PORT_MESSAGE }, ports: [port] } as unknown as MessageEvent);
      }
    },
  };
}

type Responder = (request: { id: number; method: string; params?: unknown }) => unknown;

/** A MessagePort whose "engine" answers with `respond` (or never, if it returns undefined). */
export class FakePort {
  onmessage: ((event: MessageEvent) => void) | null = null;
  closed = false;
  readonly sent: { id: number; method: string; params?: unknown }[] = [];

  constructor(private readonly respond: Responder = defaultResponder) {}

  postMessage(message: { id: number; method: string; params?: unknown }): void {
    this.sent.push(message);
    const reply = this.respond(message);
    if (reply !== undefined) {
      queueMicrotask(() => {
        this.onmessage?.({ data: reply } as MessageEvent);
      });
    }
  }

  /** Delivers any message, as if the engine host sent it. */
  receive(data: unknown): void {
    this.onmessage?.({ data } as MessageEvent);
  }

  close(): void {
    this.closed = true;
  }
}

export function defaultResponder(request: { id: number; method: string }): unknown {
  if (request.method === 'engine.info') {
    return { id: request.id, result: ENGINE_INFO };
  }
  return { id: request.id, result: { echo: null, requests: 1 } };
}
