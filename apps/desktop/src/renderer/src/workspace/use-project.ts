import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { StackWerkApi } from '@shared/api';
import { projectName, type Project, type Recovery } from '@shared/project';

import { isDirty, projectKey, projectOf } from './model';
import type { Workspace } from './use-workspace';

/** How long after the last change the recovery copy is written (ms). */
export const AUTOSAVE_DELAY = 1000;

type RecoveryCopy = Recovery & { readonly missing: readonly string[] };

export interface ProjectControls {
  /** The project file; `null` for a new project. */
  readonly path: string | null;
  readonly dirty: boolean;
  /** Starts a new project (after asking about unsaved changes). */
  readonly create: () => Promise<void>;
  /** Opens `path`, or a project the user chooses. */
  readonly open: (path?: string) => Promise<void>;
  /** Saves (to a new file with `as`); true when it was saved. */
  readonly save: (as: boolean) => Promise<boolean>;
  /** The window is to close: asks about unsaved changes first. */
  readonly close: () => Promise<void>;
  /** A session that did not end cleanly, waiting to be restored or discarded. */
  readonly recovery: {
    readonly copy: RecoveryCopy;
    readonly restore: () => Promise<void>;
    readonly discard: () => void;
  } | null;
}

/** The name of a path's last segment. */
function baseName(path: string): string {
  return path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

/**
 * The session as a project: opening and saving `.stackwerk` files, asking
 * before unsaved changes are lost, and a recovery copy of unsaved work.
 * `clear` empties the session (frames and the engine's results).
 */
export function useProject(
  api: StackWerkApi,
  workspace: Workspace,
  clear: () => void,
): ProjectControls {
  const { t } = useTranslation();
  const { state, dispatch, importPaths } = workspace;
  const [path, setPath] = useState<string | null>(null);
  /** `undefined` while it is looked for; `null` when there is none (any more). */
  const [pending, setPending] = useState<RecoveryCopy | null | undefined>(undefined);
  const { frames, fusion, selected } = state;
  const project: Project = useMemo(
    () => projectOf(frames, fusion, selected),
    [frames, fusion, selected],
  );
  const dirty = isDirty(state);
  const name = path === null ? null : projectName(path);

  useEffect(() => {
    void api.project.recovery().then(setPending);
  }, [api]);

  useEffect(() => {
    api.project.setState({ name, dirty });
  }, [api, name, dirty]);

  // The recovery copy follows the unsaved work, once an older copy was
  // restored or discarded.
  useEffect(() => {
    if (pending !== null) {
      return;
    }
    const timer = setTimeout(() => {
      api.project.autosave(dirty ? { path, project } : null);
    }, AUTOSAVE_DELAY);
    return () => {
      clearTimeout(timer);
    };
  }, [api, pending, dirty, path, project]);

  const save = async (as: boolean): Promise<boolean> => {
    const key = projectKey(state);
    const target = await api.project.save(project, as ? null : path);
    if (target === null) {
      return false;
    }
    setPath(target);
    dispatch({ type: 'saved', key });
    dispatch({ type: 'notice', message: t('project.saved', { path: target }) });
    return true;
  };

  /** Whether the current work may be replaced (saved first if asked to). */
  const proceed = async (): Promise<boolean> => {
    if (!dirty) {
      return true;
    }
    const choice = await api.project.confirmDiscard(name);
    return choice === 'discard' || (choice === 'save' && (await save(false)));
  };

  const load = async (
    opened: { path: string | null; project: Project; missing: readonly string[] },
    clean: boolean,
  ): Promise<void> => {
    clear();
    const missing = new Set(opened.missing);
    await importPaths(opened.project.frames.map((f) => f.path).filter((p) => !missing.has(p)));
    dispatch({ type: 'restore', project: opened.project, clean });
    setPath(opened.path);
    if (missing.size > 0) {
      const names = opened.missing.map(baseName).join(', ');
      dispatch({ type: 'notice', message: t('project.missing', { names }) });
    }
  };

  return {
    path,
    dirty,
    create: async () => {
      if (await proceed()) {
        clear();
        setPath(null);
      }
    },
    open: async (file?: string) => {
      if (!(await proceed())) {
        return;
      }
      try {
        const opened = await api.project.open(file);
        if (opened !== null) {
          await load(opened, true);
        }
      } catch (error) {
        const message = error instanceof Error ? error.message : String(error);
        dispatch({ type: 'failed', message: t('project.openFailed', { message }) });
      }
    },
    save,
    close: async () => {
      if (await proceed()) {
        api.project.close();
      }
    },
    recovery:
      pending === undefined || pending === null
        ? null
        : {
            copy: pending,
            restore: async () => {
              setPending(null);
              await load(pending, false);
            },
            discard: () => {
              setPending(null);
              api.project.autosave(null);
            },
          },
  };
}
