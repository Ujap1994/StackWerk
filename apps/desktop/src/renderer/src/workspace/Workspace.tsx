import { useState, type DragEvent, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import type { StackWerkApi } from '@shared/api';
import type { Settings } from '@shared/settings';

import type { EngineClient } from '../engine-client';
import { ExportDialog } from './ExportDialog';
import { Filmstrip } from './Filmstrip';
import { Inspector } from './Inspector';
import { fraction, includedPaths } from './model';
import { useWorkspace } from './use-workspace';
import { Viewer } from './Viewer';

/** The stacking workspace: import, filmstrip, viewer, inspector and export. */
export function Workspace({
  api,
  client,
  settings,
  welcome,
}: {
  api: StackWerkApi;
  client: EngineClient;
  settings: Settings;
  welcome: (actions: ReactElement) => ReactElement;
}): ReactElement {
  const { t } = useTranslation();
  const workspace = useWorkspace(api, client, settings);
  const { state, dispatch } = workspace;
  const [dropping, setDropping] = useState(false);
  const [exporting, setExporting] = useState(false);
  const busy = state.importing !== null || state.rendering !== null;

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
      </div>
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

  const selected = state.frames[state.selected] ?? null;
  return (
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
        <div className="workspace__grid">
          <Filmstrip
            frames={state.frames}
            selected={state.selected}
            disabled={busy}
            dispatch={dispatch}
            onAdd={() => {
              open('files');
            }}
          />
          <Viewer
            frame={selected}
            frameIndex={state.selected}
            result={state.result}
            loadTile={workspace.loadTile}
          />
          <Inspector
            fusion={state.fusion}
            rendering={state.rendering}
            result={state.result}
            canRender={includedPaths(state).length > 0 && state.importing === null}
            locked={state.importing !== null || (state.rendering !== null && state.result === null)}
            onFusion={workspace.chooseFusion}
            onRender={() => {
              void workspace.render();
            }}
            onCancel={workspace.cancel}
            onExport={() => {
              setExporting(true);
            }}
          />
        </div>
      )}
      {dropping ? (
        <div className="dropzone" aria-hidden="true">
          {t('workspace.drop')}
        </div>
      ) : null}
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
  );
}
