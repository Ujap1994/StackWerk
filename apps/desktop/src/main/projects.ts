import { existsSync } from 'node:fs';
import { mkdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import * as nodePath from 'node:path';

import {
  parseProject,
  projectFile,
  type OpenedProject,
  type Project,
  type Recovery,
} from '@shared/project';

/** The path functions of one operating system (replaceable in tests). */
export type PathApi = Pick<
  typeof nodePath,
  'dirname' | 'isAbsolute' | 'relative' | 'resolve' | 'sep'
>;

/**
 * A frame path as a project file stores it: relative to the project's
 * folder with `/`, or absolute when there is no relative path (another
 * drive on Windows).
 */
export function storedPath(path: string, folder: string, paths: PathApi = nodePath): string {
  const relative = paths.relative(folder, path);
  return paths.isAbsolute(relative) ? path : relative.split(paths.sep).join('/');
}

/** The project with frame paths relative to `file`'s folder. */
export function relativeProject(
  project: Project,
  file: string,
  paths: PathApi = nodePath,
): Project {
  const folder = paths.dirname(file);
  return {
    ...project,
    frames: project.frames.map((f) => ({ ...f, path: storedPath(f.path, folder, paths) })),
  };
}

/** The project with frame paths made absolute from `file`'s folder. */
export function absoluteProject(
  project: Project,
  file: string,
  paths: PathApi = nodePath,
): Project {
  const folder = paths.dirname(file);
  return {
    ...project,
    frames: project.frames.map((f) => ({ ...f, path: paths.resolve(folder, f.path) })),
  };
}

/** Writes `text` to `file` through a temporary file, so a crash never leaves half a file. */
async function writeAtomically(file: string, text: string): Promise<void> {
  await mkdir(nodePath.dirname(file), { recursive: true });
  const temporary = `${file}.tmp`;
  await writeFile(temporary, text);
  await rename(temporary, file);
}

/** The frames of a project that are not there. */
function missingFrames(project: Project): string[] {
  return project.frames.map((f) => f.path).filter((path) => !existsSync(path));
}

/**
 * Reads a project file.
 *
 * @throws If the file cannot be read or is no StackWerk project.
 */
export async function readProject(file: string): Promise<OpenedProject> {
  const project = parseProject(JSON.parse(await readFile(file, 'utf8')));
  if (project === null) {
    throw new Error(`${file} is not a StackWerk project`);
  }
  const absolute = absoluteProject(project, file);
  return { path: file, project: absolute, missing: missingFrames(absolute) };
}

/** Writes a project file (frame paths relative to it). */
export async function writeProject(file: string, project: Project): Promise<void> {
  const text = JSON.stringify(projectFile(relativeProject(project, file)), null, 2);
  await writeAtomically(file, `${text}\n`);
}

/** The recovery copy, if there is a valid one, with its missing frames. */
export async function readRecovery(
  file: string,
): Promise<(Recovery & { readonly missing: readonly string[] }) | null> {
  try {
    const value = JSON.parse(await readFile(file, 'utf8')) as Record<string, unknown>;
    const project = parseProject(value['project']);
    const path = value['path'];
    if (project === null || (path !== null && typeof path !== 'string')) {
      return null;
    }
    return { path, project, missing: missingFrames(project) };
  } catch {
    // No recovery copy (or a damaged one).
    return null;
  }
}

/** Keeps a recovery copy of an unsaved session, or removes it (`null`). */
export async function writeRecovery(file: string, recovery: Recovery | null): Promise<void> {
  if (recovery === null) {
    await rm(file, { force: true });
    return;
  }
  const value = { path: recovery.path, project: projectFile(recovery.project) };
  await writeAtomically(file, `${JSON.stringify(value)}\n`);
}
