import { useCallback, useReducer, useRef, type Dispatch } from 'react';
import { useTranslation } from 'react-i18next';

import type { SaveExtension, StackWerkApi } from '@shared/api';

import type { EngineClient, EngineError, EngineJob, JobProgress } from '../engine-client';
import { decodeDepth, type DepthMap, type DepthReply } from './contribution';
import type { HistogramData } from './Histogram';
import {
  defaultExportPath,
  fusionParams,
  includedPaths,
  INITIAL_STATE,
  reduce,
  sameFusion,
  type Action,
  type Frame,
  type FusionChoice,
  type Method,
  type RenderResult,
  type WorkspaceState,
} from './model';

import type { ColorSpaceName, Settings } from '@shared/settings';

export { COLOR_SPACES, type ColorSpaceName } from '@shared/settings';

export interface ExportOptions {
  readonly extension: SaveExtension;
  readonly depth: 8 | 16 | 32;
  readonly colorSpace: ColorSpaceName;
  readonly stripPersonal: boolean;
  readonly depthMap: boolean;
}

export interface Tile {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly image: string;
}

/** How a tile is made. */
export interface TileOptions {
  /** PNG for pixel-accurate views, else JPEG. */
  readonly lossless: boolean;
  /** Clipped highlights in red and clipped shadows in blue. */
  readonly clipping: boolean;
}

export interface Workspace {
  readonly state: WorkspaceState;
  readonly dispatch: Dispatch<Action>;
  readonly importPaths: (paths: readonly string[]) => Promise<void>;
  readonly render: (fusion?: FusionChoice) => Promise<void>;
  /** Changes the fusion choice; after a result, previews it and renders it again. */
  readonly chooseFusion: (action: FusionAction) => void;
  readonly cancel: () => void;
  readonly exportResult: (options: ExportOptions) => Promise<void>;
  readonly loadTile: (
    x: number,
    y: number,
    width: number,
    height: number,
    maxSize: number,
    options: TileOptions,
  ) => Promise<Tile>;
  /** The histogram of the full result. */
  readonly loadHistogram: () => Promise<HistogramData>;
  /** Where each frame is in best focus in the result of these fusion settings. */
  readonly loadDepth: (fusion: FusionChoice) => Promise<DepthMap>;
}

type ImportedFrame = Omit<Frame, 'included'>;

export type FusionAction = Extract<Action, { type: 'preset' } | { type: 'method' }>;

interface PreviewReply {
  readonly width: number;
  readonly height: number;
  readonly method: Method;
  readonly preview: string;
}

interface RenderReply {
  readonly width: number;
  readonly height: number;
  readonly method: Method;
  readonly preview: string;
  readonly frames: readonly { readonly index: number; readonly flags: readonly string[] }[];
}

/** The name of a path's last segment. */
function baseName(path: string): string {
  return path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

/** The engine parameters the settings ask for (memory budget, scratch folder). */
function engineParams(settings: Settings): Record<string, unknown> {
  return {
    ...(settings.memoryGb === null
      ? {}
      : { memoryBudget: Math.round(settings.memoryGb * 2 ** 30) }),
    ...(settings.scratchFolder === null ? {} : { scratchFolder: settings.scratchFolder }),
  };
}

export function useWorkspace(
  api: StackWerkApi,
  client: EngineClient,
  settings: Settings,
): Workspace {
  const { t } = useTranslation();
  const [state, dispatch] = useReducer(reduce, INITIAL_STATE);
  const runningRef = useRef<EngineJob | null>(null);
  /** Counts fusion choices, so that only the latest one is shown. */
  const choiceRef = useRef(0);

  /**
   * Runs a job, reporting progress; failures become messages (and log lines).
   * A new job replaces (and cancels) a running one, whose end is ignored.
   */
  const run = useCallback(
    async (method: string, params: unknown, onProgress?: (progress: JobProgress) => void) => {
      runningRef.current?.cancel();
      const job = client.startJob(method, params, onProgress);
      runningRef.current = job;
      try {
        const value = await job.result;
        return runningRef.current === job ? value : undefined;
      } catch (error) {
        if (runningRef.current !== job) {
          return undefined;
        }
        // Jobs only ever fail with engine errors.
        const failure = error as EngineError;
        if (failure.code === 'cancelled') {
          dispatch({ type: 'cancelled' });
        } else {
          api.log('error', `${method}: ${failure.code}: ${failure.message}`);
          const key = failure.code === 'disconnected' ? 'errors.disconnected' : 'errors.failed';
          dispatch({ type: 'failed', message: t(key, { message: failure.message }) });
        }
        return undefined;
      } finally {
        if (runningRef.current === job) {
          runningRef.current = null;
        }
      }
    },
    [api, client, t],
  );

  const importPaths = useCallback(
    async (paths: readonly string[]) => {
      if (paths.length === 0) {
        return;
      }
      dispatch({ type: 'importStarted' });
      const params = { paths, thumbnailSize: 192, ...engineParams(settings) };
      const reply = (await run('stack.import', params, (progress) => {
        dispatch({ type: 'importProgress', progress });
      })) as { frames: ImportedFrame[] } | undefined;
      if (reply !== undefined) {
        dispatch({ type: 'imported', frames: reply.frames });
        if (reply.frames.length === 0) {
          dispatch({ type: 'failed', message: t('errors.noImages') });
        }
      }
    },
    [run, settings, t],
  );

  const render = useCallback(
    async (fusion: FusionChoice = state.fusion) => {
      const paths = includedPaths(state);
      dispatch({ type: 'renderStarted' });
      const params = {
        paths,
        order: 'given',
        ...fusionParams(fusion),
        ...engineParams(settings),
        previewSize: 2048,
      };
      const reply = (await run('stack.render', params, (progress) => {
        dispatch({ type: 'renderProgress', progress });
      })) as RenderReply | undefined;
      if (reply !== undefined) {
        const flagged = reply.frames
          .filter((f) => f.flags.length > 0)
          .map((f) => baseName(paths[f.index] ?? ''));
        const result: RenderResult = {
          width: reply.width,
          height: reply.height,
          method: reply.method,
          preview: reply.preview,
          flagged,
          fusion,
          full: true,
        };
        dispatch({ type: 'rendered', result });
      }
    },
    [run, settings, state],
  );

  const chooseFusion = useCallback(
    (action: FusionAction) => {
      dispatch(action);
      const fusion = reduce(state, action).fusion;
      const shown = state.result;
      if (shown === null || (shown.full && sameFusion(shown.fusion, fusion))) {
        return;
      }
      // A quick preview from the engine's reduced frames, then the full
      // resolution (with the alignment it already has).
      const choice = ++choiceRef.current;
      runningRef.current?.cancel();
      void (async () => {
        let reply: PreviewReply | undefined;
        try {
          reply = (await client.startJob('stack.preview', {
            ...fusionParams(fusion),
            previewSize: 2048,
          }).result) as PreviewReply;
        } catch {
          // Without reduced frames the full render alone shows the result.
        }
        if (choice !== choiceRef.current) {
          return;
        }
        if (reply !== undefined) {
          dispatch({
            type: 'previewed',
            result: { ...reply, flagged: shown.flagged, fusion, full: false },
          });
        }
        await render(fusion);
      })();
    },
    [client, render, state],
  );

  const cancel = useCallback(() => {
    runningRef.current?.cancel();
  }, []);

  const exportResult = useCallback(
    async (options: ExportOptions) => {
      const suggested = defaultExportPath(state.frames, options.extension);
      const path = await api.files.saveAs(suggested, options.extension);
      if (path === null) {
        return;
      }
      const depthMapPath = options.depthMap
        ? path.replace(/(\.[^./\\]+)?$/, '-depth.png')
        : undefined;
      const reply = await run('stack.export', {
        path,
        depth: options.depth,
        colorSpace: options.colorSpace,
        stripPersonal: options.stripPersonal,
        ...(depthMapPath === undefined ? {} : { depthMapPath }),
      });
      if (reply !== undefined) {
        // The next export starts with these choices.
        const { extension, depth, colorSpace, stripPersonal } = options;
        void api.settings.set({
          exportDefaults: { extension, depth, colorSpace, stripPersonal },
        });
        api.log('info', `exported ${path}`);
        dispatch({ type: 'notice', message: t('export.saved', { path }) });
      }
    },
    [api, run, state.frames, t],
  );

  const loadTile = useCallback(
    async (
      x: number,
      y: number,
      width: number,
      height: number,
      maxSize: number,
      options: TileOptions,
    ) =>
      (await client.startJob('result.tile', { x, y, width, height, maxSize, ...options })
        .result) as Tile,
    [client],
  );

  const loadHistogram = useCallback(
    async () => (await client.startJob('result.histogram', {}).result) as HistogramData,
    [client],
  );

  const loadDepth = useCallback(
    async (fusion: FusionChoice) =>
      decodeDepth(
        (await client.startJob('result.depth', { ...fusionParams(fusion), maxSize: 1024 })
          .result) as DepthReply,
      ),
    [client],
  );

  return {
    state,
    dispatch,
    importPaths,
    render,
    chooseFusion,
    cancel,
    exportResult,
    loadTile,
    loadDepth,
    loadHistogram,
  };
}
