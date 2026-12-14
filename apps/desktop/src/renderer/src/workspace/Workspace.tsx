import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type DragEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent,
  type ReactElement,
} from 'react';
import { useTranslation } from 'react-i18next';

import type { StackWerkApi } from '@shared/api';
import {
  COMMANDS,
  commandFor,
  effectiveShortcuts,
  formatShortcut,
  isMacPlatform,
  isMenuCommand,
  MENU_COMMANDS,
  MENU_SHORTCUTS,
  shortcutOf,
  type CommandId,
  type MenuCommandId,
} from '@shared/commands';
import { LINKS } from '@shared/links';
import { projectName } from '@shared/project';
import { DEFAULT_PANELS, PANEL_RANGE, type PanelWidths, type Settings } from '@shared/settings';

import { CommandPalette, type PaletteEntry } from '../components/CommandPalette';
import { HelpContext } from '../components/HelpTip';
import {
  ContextMenu,
  menuPosition,
  type MenuItem,
  type MenuRequest,
} from '../components/ContextMenu';
import { Modal } from '../components/Modal';
import { Splitter } from '../components/Splitter';
import type { EngineClient } from '../engine-client';
import { shares, type DepthMap } from './contribution';
import { ExportDialog } from './ExportDialog';
import { Filmstrip } from './Filmstrip';
import type { HistogramData } from './Histogram';
import { Inspector } from './Inspector';
import { fraction, includedPaths, resultFrames, type Frame } from './model';
import { useProject, type ProjectControls } from './use-project';
import { useWorkspace } from './use-workspace';
import { fusionLabel } from './labels';
import { Viewer, type CompareSource, type ContributionView, type ViewerHandle } from './Viewer';

/** The frames of no result (one array, so that hooks see no change). */
const NO_PATHS: readonly string[] = [];

/** A loaded contribution map, for the result whose preview is `key`. */
interface LoadedMap {
  readonly key: string;
  readonly map: DepthMap | null;
}

/** The stacking workspace: import, filmstrip, viewer, inspector and export. */
export function Workspace({
  api,
  client,
  settings,
  welcome,
  onDialog,
}: {
  api: StackWerkApi;
  client: EngineClient;
  settings: Settings;
  welcome: (actions: ReactElement) => ReactElement;
  /** Opens one of the app's dialogs (for the command palette). */
  onDialog: (dialog: 'settings' | 'about' | 'disclaimer') => void;
}): ReactElement {
  const { t } = useTranslation();
  const workspace = useWorkspace(api, client, settings);
  const { state, dispatch } = workspace;
  const [dropping, setDropping] = useState(false);
  const [exporting, setExporting] = useState(false);
  const busy = state.importing !== null || state.rendering !== null;
  // Inline help opens pages of the documentation.
  const openHelp = useCallback(
    (page: string) => {
      api.app.openExternal(`${LINKS.documentation}${page}`);
    },
    [api],
  );

  // Panel widths: live while dragging, stored at the end of a change.
  const [panels, setPanels] = useState<PanelWidths>(settings.panels);
  const [storedPanels, setStoredPanels] = useState(settings.panels);
  if (storedPanels !== settings.panels) {
    setStoredPanels(settings.panels);
    setPanels(settings.panels);
  }
  const resize = (key: keyof PanelWidths, width: number): void => {
    setPanels((p) => ({ ...p, [key]: width }));
  };
  const keep = (key: keyof PanelWidths, width: number): void => {
    void api.settings.set({ panels: { ...panels, [key]: width } });
  };

  // The contribution map of the shown result, loaded while it is on.
  const [showMap, setShowMap] = useState(false);
  const [loaded, setLoaded] = useState<LoadedMap | null>(null);
  const preview = state.result?.preview ?? null;
  const fusion = state.result?.fusion ?? null;
  const resultId = state.result?.id ?? null;
  const resultPaths = state.result?.paths ?? NO_PATHS;
  const { loadDepth } = workspace;
  useEffect(() => {
    if (!showMap || preview === null || fusion === null) {
      return;
    }
    let active = true;
    const done = (map: DepthMap | null): void => {
      if (active) {
        setLoaded({ key: preview, map });
      }
    };
    loadDepth(fusion, resultId).then(done, () => {
      done(null);
    });
    return () => {
      active = false;
    };
  }, [showMap, preview, fusion, resultId, loadDepth]);
  const current = loaded !== null && loaded.key === preview ? loaded : null;
  const map = showMap ? (current?.map ?? null) : null;
  const contributions: ContributionView | null = showMap
    ? {
        map,
        failed: current !== null && current.map === null,
        frames: resultFrames(state.frames, resultPaths),
      }
    : null;
  // The histogram of each full result, and whether clipping is shown.
  const [clipping, setClipping] = useState(false);
  const [histogram, setHistogram] = useState<{ key: string; data: HistogramData } | null>(null);
  const full = state.result?.full === true;
  const { loadHistogram } = workspace;
  useEffect(() => {
    if (preview === null || !full) {
      return;
    }
    let active = true;
    loadHistogram(resultId).then(
      (data) => {
        if (active) {
          setHistogram({ key: preview, data });
        }
      },
      () => undefined,
    );
    return () => {
      active = false;
    };
  }, [preview, full, resultId, loadHistogram]);

  // The result can be compared with the selected frame (if it is one of
  // the result's frames) and with the other results.
  const compareSources = useMemo(() => {
    const sources: CompareSource[] = [];
    const chosen = state.frames[state.selected];
    const position = chosen === undefined ? -1 : resultPaths.indexOf(chosen.path);
    if (chosen !== undefined && position >= 0) {
      sources.push({
        kind: 'frame',
        key: `frame:${chosen.path}`,
        label: t('viewer.compareFrame', { index: state.selected + 1, name: chosen.name }),
        path: chosen.path,
        frame: position,
      });
    }
    for (const kept of [...state.history].reverse()) {
      if (kept.id !== resultId) {
        sources.push({
          kind: 'result',
          key: `result:${String(kept.id)}`,
          label: fusionLabel(t, kept.method, kept.fusion.preset),
          result: kept,
        });
      }
    }
    return sources;
  }, [state.frames, state.selected, state.history, resultPaths, resultId, t]);

  const frameShares = useMemo(() => {
    if (map === null) {
      return null;
    }
    const byFrame = shares(map);
    const share = new Map(
      resultFrames(state.frames, resultPaths).map((f, k) => [f.position, byFrame[k]]),
    );
    return state.frames.map((_, i) => share.get(i));
  }, [map, state.frames, resultPaths]);

  // The session as a project; clearing it also frees the engine's results.
  const project = useProject(api, workspace, () => {
    workspace.forget(state.history.map((r) => r.id));
    dispatch({ type: 'clear' });
  });
  // Menu commands use the newest project controls.
  const controlsRef = useRef<ProjectControls>(project);
  useEffect(() => {
    controlsRef.current = project;
  });
  useEffect(() => {
    const stopMenu = api.app.onMenuAction((action) => {
      const current = controlsRef.current;
      const commands: Partial<Record<typeof action, () => Promise<unknown>>> = {
        newProject: current.create,
        openProject: () => current.open(),
        saveProject: () => current.save(false),
        saveProjectAs: () => current.save(true),
        close: current.close,
      };
      void commands[action]?.();
    });
    const stopOpen = api.project.onOpenPath((path) => {
      void controlsRef.current.open(path);
    });
    return () => {
      stopMenu();
      stopOpen();
    };
  }, [api]);

  const open = (kind: 'files' | 'folder'): void => {
    void api.files.open(kind).then((paths) => workspace.importPaths(paths));
  };
  const onDrop = (event: DragEvent<HTMLDivElement>): void => {
    event.preventDefault();
    setDropping(false);
    const paths = Array.from(event.dataTransfer.files, (file) => api.files.pathFor(file)).filter(
      (p) => p !== '',
    );
    void workspace.importPaths(paths);
  };

  const importActions = (
    <div className="import" data-testid="import">
      <h2 className="import__title">{t('workspace.importTitle')}</h2>
      <p className="import__text">{t('workspace.importText')}</p>
      <div className="import__buttons">
        <button
          type="button"
          className="button button--primary"
          data-testid="open-files"
          disabled={busy}
          onClick={() => {
            open('files');
          }}
        >
          {t('workspace.openFiles')}
        </button>
        <button
          type="button"
          className="button"
          data-testid="open-folder"
          disabled={busy}
          onClick={() => {
            open('folder');
          }}
        >
          {t('workspace.openFolder')}
        </button>
        <button
          type="button"
          className="button"
          data-testid="open-project"
          disabled={busy}
          onClick={() => {
            void project.open();
          }}
        >
          {t('workspace.openProject')}
        </button>
      </div>
      {settings.recentProjects.length > 0 ? (
        <div className="recent" data-testid="recent-projects">
          <span className="recent__title">{t('project.openRecent')}</span>
          <ul className="recent__list">
            {settings.recentProjects.slice(0, 5).map((file) => (
              <li key={file}>
                <button
                  type="button"
                  className="link-button recent__item"
                  title={file}
                  disabled={busy}
                  onClick={() => {
                    void project.open(file);
                  }}
                >
                  {projectName(file)}
                </button>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      {state.importing !== null ? (
        <div className="progress" data-testid="import-progress">
          <progress max={1} value={fraction(state.importing)} />
          <span>
            {t('workspace.importing', { done: state.importing.done, total: state.importing.total })}
          </span>
        </div>
      ) : null}
    </div>
  );

  // Commands: in the palette and on their keyboard shortcuts.
  const viewerRef = useRef<ViewerHandle>(null);
  const [palette, setPalette] = useState(0);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const hasFrames = state.frames.length > 0;
  const shown = state.history.findIndex((r) => r.id === state.result?.id);
  // What each command can do now (plain values), and what it does.
  const available: Record<CommandId | MenuCommandId, boolean> = {
    palette: true,
    openFiles: !busy,
    openFolder: !busy,
    render: !busy && includedPaths(state).length > 0,
    renderAll: !busy && includedPaths(state).length > 0,
    cancel: busy,
    export: full && !busy,
    fit: hasFrames,
    actualSize: hasFrames,
    zoomIn: hasFrames,
    zoomOut: hasFrames,
    loupe: full,
    contributions: state.result !== null,
    clipping: full,
    compare: full,
    previousFrame: state.selected > 0,
    nextFrame: state.selected < state.frames.length - 1,
    toggleFrame: hasFrames && !busy,
    previousResult: state.rendering === null && shown > 0,
    nextResult: state.rendering === null && shown >= 0 && shown < state.history.length - 1,
    help: true,
    newProject: !busy,
    openProject: !busy,
    saveProject: hasFrames,
    saveProjectAs: hasFrames,
    settings: true,
    about: true,
    disclaimer: true,
  };
  const actions: Record<CommandId | MenuCommandId, () => void> = {
    palette: () => {
      setPalette((n) => n + 1);
      setPaletteOpen(true);
    },
    openFiles: () => {
      open('files');
    },
    openFolder: () => {
      open('folder');
    },
    render: () => {
      void workspace.render();
    },
    renderAll: () => {
      void workspace.renderAll();
    },
    cancel: workspace.cancel,
    export: () => {
      setExporting(true);
    },
    fit: () => {
      viewerRef.current?.fit();
    },
    actualSize: () => {
      viewerRef.current?.actualSize();
    },
    zoomIn: () => {
      viewerRef.current?.zoomIn();
    },
    zoomOut: () => {
      viewerRef.current?.zoomOut();
    },
    loupe: () => {
      viewerRef.current?.toggleLoupe();
    },
    contributions: () => {
      setShowMap(!showMap);
    },
    clipping: () => {
      setClipping(!clipping);
    },
    compare: () => {
      viewerRef.current?.cycleCompare();
    },
    previousFrame: () => {
      dispatch({ type: 'select', index: state.selected - 1 });
    },
    nextFrame: () => {
      dispatch({ type: 'select', index: state.selected + 1 });
    },
    toggleFrame: () => {
      dispatch({ type: 'toggle', index: state.selected });
    },
    previousResult: () => {
      dispatch({ type: 'step', by: -1 });
    },
    nextResult: () => {
      dispatch({ type: 'step', by: 1 });
    },
    help: () => {
      api.app.openExternal(LINKS.documentation);
    },
    newProject: () => {
      void project.create();
    },
    openProject: () => {
      void project.open();
    },
    saveProject: () => {
      void project.save(false);
    },
    saveProjectAs: () => {
      void project.save(true);
    },
    settings: () => {
      onDialog('settings');
    },
    about: () => {
      onDialog('about');
    },
    disclaimer: () => {
      onDialog('disclaimer');
    },
  };
  const commandsRef = useRef({ available, actions });
  useEffect(() => {
    commandsRef.current = { available, actions };
  });
  const isMac = isMacPlatform(navigator.userAgent);
  const shortcuts = useMemo(() => effectiveShortcuts(settings.shortcuts), [settings.shortcuts]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      // Not while typing, in a dialog, or when a control used the key.
      const target = event.target as HTMLElement;
      const typing =
        target.matches('input:not([type=checkbox]):not([type=radio]), textarea, select') ||
        target.isContentEditable;
      if (event.defaultPrevented || typing || document.querySelector('dialog[open]') !== null) {
        return;
      }
      const shortcut = shortcutOf(event, isMac);
      const id = shortcut === null ? undefined : commandFor(shortcuts, shortcut);
      if (id !== undefined && commandsRef.current.available[id]) {
        event.preventDefault();
        commandsRef.current.actions[id]();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
    };
  }, [isMac, shortcuts]);
  // Context menus: of the image, of a frame and of a result.
  const [menu, setMenu] = useState<MenuRequest | null>(null);
  const shortcutText = (id: CommandId | MenuCommandId): string | null => {
    const shortcut = isMenuCommand(id) ? MENU_SHORTCUTS[id] : shortcuts[id];
    return shortcut === null ? null : formatShortcut(shortcut, isMac);
  };
  const commandItem = (id: CommandId, separated = false): MenuItem => ({
    label: t(`commands.${id}`),
    shortcut: shortcutText(id),
    enabled: available[id],
    run: () => {
      commandsRef.current.actions[id]();
    },
    ...(separated ? { separated: true } : {}),
  });
  type MenuEvent = MouseEvent<HTMLElement> | ReactKeyboardEvent<HTMLElement>;
  const openMenu = (event: MenuEvent, items: MenuItem[]): void => {
    setMenu({ ...menuPosition(event), items });
  };
  const viewerMenu = (event: MenuEvent): void => {
    openMenu(event, [
      commandItem('fit'),
      commandItem('actualSize'),
      commandItem('zoomIn'),
      commandItem('zoomOut'),
      commandItem('loupe', true),
      commandItem('contributions'),
      commandItem('clipping'),
      commandItem('compare'),
      commandItem('export', true),
    ]);
  };
  const frameMenu = (frame: Frame, index: number, event: MenuEvent): void => {
    const last = state.frames.length - 1;
    openMenu(event, [
      {
        label: t(frame.included ? 'filmstrip.menuLeaveOut' : 'filmstrip.menuInclude'),
        shortcut: index === state.selected ? shortcutText('toggleFrame') : null,
        enabled: !busy,
        run: () => {
          dispatch({ type: 'toggle', index });
        },
      },
      {
        label: t('filmstrip.menuUp'),
        shortcut: null,
        enabled: !busy && index > 0,
        run: () => {
          dispatch({ type: 'move', index, by: -1 });
        },
      },
      {
        label: t('filmstrip.menuDown'),
        shortcut: null,
        enabled: !busy && index < last,
        run: () => {
          dispatch({ type: 'move', index, by: 1 });
        },
      },
      {
        label: t('filmstrip.menuCompare'),
        shortcut: null,
        enabled: full && resultPaths.includes(frame.path),
        separated: true,
        run: () => {
          dispatch({ type: 'select', index });
          viewerRef.current?.compareWith(`frame:${frame.path}`);
        },
      },
    ]);
  };
  const resultMenu = (id: number, event: MenuEvent): void => {
    openMenu(event, [
      {
        label: t('results.menuShow'),
        shortcut: null,
        enabled: !busy && id !== resultId,
        run: () => {
          dispatch({ type: 'show', id });
        },
      },
      {
        label: t('results.menuCompare'),
        shortcut: null,
        enabled: full && id !== resultId,
        run: () => {
          viewerRef.current?.compareWith(`result:${String(id)}`);
        },
      },
      {
        label: t('results.menuForget'),
        shortcut: null,
        enabled: !busy,
        separated: true,
        run: () => {
          workspace.forget([id]);
        },
      },
    ]);
  };

  const paletteEntries: PaletteEntry[] = [...COMMANDS, ...MENU_COMMANDS]
    .filter((id) => id !== 'palette')
    .map((id) => {
      return {
        id,
        label: t(`commands.${id}`),
        shortcut: shortcutText(id),
        enabled: available[id],
        run: () => {
          commandsRef.current.actions[id]();
        },
      };
    });

  const selected = state.frames[state.selected] ?? null;
  return (
    <HelpContext value={openHelp}>
      <div
        className={`workspace${dropping ? ' workspace--dropping' : ''}`}
        data-testid="workspace"
        onDragOver={(event) => {
          event.preventDefault();
          setDropping(true);
        }}
        onDragLeave={() => {
          setDropping(false);
        }}
        onDrop={onDrop}
      >
        {state.error !== null || state.notice !== null ? (
          <div
            className={`banner ${state.error === null ? 'banner--ok' : 'banner--error'}`}
            role="status"
            data-testid="banner"
          >
            <span>{state.error ?? state.notice}</span>
            <button
              type="button"
              className="link-button"
              onClick={() => {
                dispatch({ type: 'dismiss' });
              }}
            >
              {t('errors.dismiss')}
            </button>
          </div>
        ) : null}
        {state.frames.length === 0 ? (
          welcome(importActions)
        ) : (
          <div
            className="workspace__grid"
            style={{
              gridTemplateColumns: `${panels.filmstrip}px 0 minmax(0, 1fr) 0 ${panels.inspector}px`,
            }}
          >
            <Filmstrip
              frames={state.frames}
              selected={state.selected}
              disabled={busy}
              contributions={frameShares}
              dispatch={(action) => {
                // Clearing the frames starts a new project.
                if (action.type === 'clear') {
                  void project.create();
                } else {
                  dispatch(action);
                }
              }}
              onAdd={() => {
                open('files');
              }}
              onMenu={frameMenu}
            />
            <Splitter
              label={t('workspace.resizeFilmstrip')}
              testId="splitter-filmstrip"
              value={panels.filmstrip}
              {...PANEL_RANGE.filmstrip}
              grow={1}
              onChange={(width) => {
                resize('filmstrip', width);
              }}
              onCommit={(width) => {
                keep('filmstrip', width);
              }}
              onReset={() => {
                resize('filmstrip', DEFAULT_PANELS.filmstrip);
                keep('filmstrip', DEFAULT_PANELS.filmstrip);
              }}
            />
            <Viewer
              ref={viewerRef}
              frame={selected}
              frameIndex={state.selected}
              result={state.result}
              loadTile={workspace.loadTile}
              loadFrameTile={workspace.loadFrameTile}
              compareSources={compareSources}
              contributions={contributions}
              clipping={clipping}
              onContributions={setShowMap}
              onPick={(index) => {
                dispatch({ type: 'select', index });
              }}
              onMenu={viewerMenu}
            />
            <Splitter
              label={t('workspace.resizeInspector')}
              testId="splitter-inspector"
              value={panels.inspector}
              {...PANEL_RANGE.inspector}
              grow={-1}
              onChange={(width) => {
                resize('inspector', width);
              }}
              onCommit={(width) => {
                keep('inspector', width);
              }}
              onReset={() => {
                resize('inspector', DEFAULT_PANELS.inspector);
                keep('inspector', DEFAULT_PANELS.inspector);
              }}
            />
            <Inspector
              fusion={state.fusion}
              rendering={state.rendering}
              result={state.result}
              canRender={includedPaths(state).length > 0 && state.importing === null}
              locked={
                state.importing !== null || (state.rendering !== null && state.result === null)
              }
              onFusion={workspace.chooseFusion}
              onRender={() => {
                void workspace.render();
              }}
              onRenderAll={() => {
                void workspace.renderAll();
              }}
              onCancel={workspace.cancel}
              onExport={() => {
                setExporting(true);
              }}
              histogram={histogram !== null && histogram.key === preview ? histogram.data : null}
              clipping={clipping}
              onClipping={setClipping}
              history={state.history}
              onShow={(id) => {
                dispatch({ type: 'show', id });
              }}
              onForget={(id) => {
                workspace.forget([id]);
              }}
              onResultMenu={resultMenu}
            />
          </div>
        )}
        {dropping ? (
          <div className="dropzone" aria-hidden="true">
            {t('workspace.drop')}
          </div>
        ) : null}
        <ContextMenu
          request={menu}
          onClose={() => {
            setMenu(null);
          }}
        />
        <CommandPalette
          key={palette}
          open={paletteOpen}
          entries={paletteEntries}
          onClose={() => {
            setPaletteOpen(false);
          }}
        />
        <Modal
          open={project.recovery !== null}
          title={t('project.recoveryTitle')}
          dismissable={false}
          testId="recovery"
        >
          <p>
            {t('project.recoveryText', {
              count: project.recovery?.copy.project.frames.length ?? 0,
            })}
          </p>
          <div className="modal__actions">
            {/* Restore first: the default (focused) choice keeps the work. */}
            <button
              type="button"
              className="button button--primary"
              data-testid="recovery-restore"
              onClick={() => {
                void project.recovery?.restore();
              }}
            >
              {t('project.restore')}
            </button>
            <button
              type="button"
              className="button"
              data-testid="recovery-discard"
              onClick={() => {
                project.recovery?.discard();
              }}
            >
              {t('project.discard')}
            </button>
          </div>
        </Modal>
        <ExportDialog
          open={exporting}
          hasDepthMap={state.result?.method === 'depthmap'}
          defaults={settings.exportDefaults}
          onExport={(options) => {
            setExporting(false);
            void workspace.exportResult(options);
          }}
          onClose={() => {
            setExporting(false);
          }}
        />
      </div>
    </HelpContext>
  );
}
