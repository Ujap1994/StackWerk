# Architecture

StackWerk runs as three kinds of processes plus the Rust engine.

```text
┌──────────────────────────── Electron app ─────────────────────────────┐
│ Renderer (sandboxed, React)        Main process                       │
│  - Welcome, dialogs, status        - Single-instance lock, window     │
│  - i18n EN/DE                      - Menu, settings, security         │
│        ▲  typed IPC (preload)         ▲                               │
│        │  engine requests via MessagePort                             │
│        ▼                              ▼                               │
│ Utility process "engine host" (crash-isolated)                        │
│  - Serves MessagePorts, restarts after a crash                        │
└───────────────────────────────────────┬───────────────────────────────┘
                                        │ Node-API (stackwerk-node)
┌───────────────────────────────────────▼───────────────────────────────┐
│ stackwerk-core: JSON request API (engine.info, engine.ping, …)        │
│ stackwerk-io / -color / -align: decoding, color, alignment            │
│ stackwerk-cli:  the same engine on the command line                   │
└───────────────────────────────────────────────────────────────────────┘
```

## Processes

**Main process** (`src/main`). Creates the single window, holds the
single-instance lock, builds the translated native menu, stores the settings
(`settings.json`, written atomically) and starts the engine host. Closing the
window quits the app on every operating system.

**Renderer** (`src/renderer`). The React interface. It runs with
`contextIsolation`, `sandbox` and without Node.js integration, under a strict
Content Security Policy (`default-src 'none'`, scripts and styles only from
the app itself, nothing remote). It is served from a private `app://stackwerk`
scheme instead of `file://`.

**Preload** (`src/preload`). Exposes one small, typed object,
`window.stackwerk`, with three groups: `app` (info, external links, menu
actions), `settings` (get, set, changes) and `engine` (status, connection).
Every IPC handler in the main process checks that the message comes from the
app's own page.

**Engine host** (`src/engine-host`). An Electron utility process that loads
the native addon and answers requests. If it crashes, the main process starts
it again (up to three times within a minute) and the UI connects to the new
process by itself.

## Talking to the engine

1. The main process starts the engine host and broadcasts its status
   (`starting`, `running`, `restarting`, `failed`, `stopped`).
2. When the engine runs, the UI asks for a connection. The main process
   creates a `MessageChannel`, gives one port to the engine host and the other
   to the window; the preload script hands it to the page.
3. The UI sends requests `{ id, method, params }` over the port. The host
   passes `{ method, params }` as JSON to the Rust engine and returns
   `{ id, result }` or `{ id, error: { code, message } }`.

Heavy work never runs in the main process or the renderer. Image data will
travel over the same ports as transferable buffers (milestone M4).

### Engine API

| Method        | Result                                         |
| ------------- | ---------------------------------------------- |
| `engine.info` | `{ name, version, os, arch, threads, debug }`  |
| `engine.ping` | `{ echo: params, requests }` (round-trip test) |

| Error code       | Meaning                                                       |
| ---------------- | ------------------------------------------------------------- |
| `invalidRequest` | The request is not a JSON object with a string `method`.      |
| `methodNotFound` | Unknown method.                                               |
| `hostError`      | The engine host could not process the request.                |
| `disconnected`   | The connection closed (for example during an engine restart). |
| `timeout`        | No answer within ten seconds.                                 |

## Internationalization

All texts live in `src/shared/i18n/en.ts` and `de.ts`. The German file is
type-checked against the English one, a unit test compares the key sets and
placeholders, and an ESLint rule (`stackwerk/no-literal-ui-text`) forbids
visible text written directly into JSX. The main process uses the same
translations for the native menu.

## Security checklist

- `contextIsolation: true`, `sandbox: true`, `nodeIntegration: false`,
  `webviewTag: false`, `webSecurity: true` for every window.
- Strict Content Security Policy, no remote content, custom `app://` scheme.
- New windows are denied; navigation away from the app is blocked; all
  permission requests are refused.
- External links open in the browser only for the project's own pages.
- Electron fuses in packaged builds: no `ELECTRON_RUN_AS_NODE`, no Node.js
  command-line options, ASAR integrity validation, app loaded only from ASAR.
