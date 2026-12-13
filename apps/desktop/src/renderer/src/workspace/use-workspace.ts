import { useCallback, useReducer, useRef, type Dispatch } from 'react';
import { useTranslation } from 'react-i18next';

import type { SaveExtension, StackWerkApi } from '@shared/api';

import type { EngineClient, EngineError, EngineJob, JobProgress } from '../engine-client';
import {
  defaultExportPath,
  includedPaths,
  INITIAL_STATE,
  reduce,
  type Action,
  type Frame,
  type Method,
  type RenderResult,
  type WorkspaceState,
} from './model';

export const COLOR_SPACES = [
  'srgb',
  'display-p3',
  'adobe-rgb-compatible',
  'prophoto',
  'linear-rec2020',
] as const;
export type ColorSpaceName = (typeof COLOR_SPACES)[number];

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

export interface Workspace {
  readonly state: WorkspaceState;
  readonly dispatch: Dispatch<Action>;
  readonly importPaths: (paths: readonly string[]) => Promise<void>;
  readonly render: () => Promise<void>;
  readonly cancel: () => void;
  readonly exportResult: (options: ExportOptions) => Promise<void>;
  readonly loadTile: (
    x: number,
    y: number,
    width: number,
    height: number,
    maxSize: number,
  ) => Promise<Tile>;
}

type ImportedFrame = Omit<Frame, 'included'>;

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

export function useWorkspace(api: StackWerkApi, client: EngineClient): Workspace {
  const { t } = useTranslation();
  const [state, dispatch] = useReducer(reduce, INITIAL_STATE);
  const runningRef = useRef<EngineJob | null>(null);

  /** Runs a job, reporting progress; failures become messages (and log lines). */
  const run = useCallback(
    async (method: string, params: unknown, onProgress?: (progress: JobProgress) => void) => {
      const job = client.startJob(method, params, onProgress);
      runningRef.current = job;
      try {
        return await job.result;
      } catch (error) {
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
        runningRef.current = null;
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
      const reply = (await run('stack.import', { paths, thumbnailSize: 192 }, (progress) => {
        dispatch({ type: 'importProgress', progress });
      })) as { frames: ImportedFrame[] } | undefined;
      if (reply !== undefined) {
        dispatch({ type: 'imported', frames: reply.frames });
        if (reply.frames.length === 0) {
          dispatch({ type: 'failed', message: t('errors.noImages') });
        }
      }
    },
    [run, t],
  );

  const render = useCallback(async () => {
    const paths = includedPaths(state);
    dispatch({ type: 'renderStarted' });
    const params = {
      paths,
      order: 'given',
      method: state.fusion.method,
      ...(state.fusion.preset === null ? {} : { preset: state.fusion.preset }),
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
      };
      dispatch({ type: 'rendered', result });
    }
  }, [run, state]);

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
        api.log('info', `exported ${path}`);
        dispatch({ type: 'notice', message: t('export.saved', { path }) });
      }
    },
    [api, run, state.frames, t],
  );

  const loadTile = useCallback(
    async (x: number, y: number, width: number, height: number, maxSize: number) =>
      (await client.startJob('result.tile', { x, y, width, height, maxSize }).result) as Tile,
    [client],
  );

  return { state, dispatch, importPaths, render, cancel, exportResult, loadTile };
}
