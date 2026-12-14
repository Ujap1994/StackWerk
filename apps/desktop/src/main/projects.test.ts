import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, posix, win32 } from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import type { Project } from '@shared/project';

import {
  absoluteProject,
  readProject,
  readRecovery,
  relativeProject,
  storedPath,
  writeProject,
  writeRecovery,
} from './projects';

const folders: string[] = [];

function folder(): string {
  const dir = mkdtempSync(join(tmpdir(), 'stackwerk-project-'));
  folders.push(dir);
  return dir;
}

function project(paths: string[]): Project {
  return {
    frames: paths.map((path, i) => ({ path, included: i !== 1 })),
    fusion: { preset: 'insects', method: 'pyramid' },
    selected: 1,
  };
}

describe('project files', () => {
  afterEach(() => {
    for (const dir of folders.splice(0)) {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('stores frame paths relative to the project', () => {
    expect(storedPath('/photos/stack/a.tif', '/photos', posix)).toBe('stack/a.tif');
    expect(storedPath('/other/a.tif', '/photos/p', posix)).toBe('../../other/a.tif');
    // Windows: backslashes become slashes; another drive stays absolute.
    expect(storedPath('C:\\Photos\\Stack\\a.tif', 'C:\\Photos', win32)).toBe('Stack/a.tif');
    expect(storedPath('D:\\a.tif', 'C:\\Photos', win32)).toBe('D:\\a.tif');
    const stored = relativeProject(project(['C:\\P\\x\\a.tif']), 'C:\\P\\p.stackwerk', win32);
    expect(stored.frames[0]?.path).toBe('x/a.tif');
    expect(absoluteProject(stored, 'C:\\P\\p.stackwerk', win32).frames[0]?.path).toBe(
      'C:\\P\\x\\a.tif',
    );
  });

  it('writes and reads projects, reporting missing frames', async () => {
    const dir = folder();
    const frames = [join(dir, 'stack', 'a.tif'), join(dir, 'stack', 'b.tif')];
    writeFileSync(join(dir, 'a.tif'), '');
    const file = join(dir, 'p.stackwerk');
    await writeProject(file, project([join(dir, 'a.tif'), ...frames]));
    const text = readFileSync(file, 'utf8');
    expect(JSON.parse(text)).toMatchObject({
      format: 'stackwerk-project',
      version: 1,
      frames: [
        { path: 'a.tif' },
        { path: 'stack/a.tif', included: false },
        { path: 'stack/b.tif' },
      ],
    });
    const opened = await readProject(file);
    expect(opened.path).toBe(file);
    expect(opened.project.frames.map((f) => f.path)).toEqual([join(dir, 'a.tif'), ...frames]);
    expect(opened.missing).toEqual(frames);
    // Something else is no project.
    writeFileSync(file, '{"format":"other"}');
    await expect(readProject(file)).rejects.toThrow('is not a StackWerk project');
    await expect(readProject(join(dir, 'missing.stackwerk'))).rejects.toThrow();
  });

  it('keeps and removes the recovery copy', async () => {
    const dir = folder();
    const file = join(dir, 'recovery.stackwerk');
    await expect(readRecovery(file)).resolves.toBeNull();
    const session = project([join(dir, 'gone.tif'), join(dir, 'gone2.tif')]);
    await writeRecovery(file, { path: null, project: session });
    await expect(readRecovery(file)).resolves.toEqual({
      path: null,
      project: session,
      missing: [join(dir, 'gone.tif'), join(dir, 'gone2.tif')],
    });
    await writeRecovery(file, { path: '/p.stackwerk', project: session });
    await expect(readRecovery(file)).resolves.toMatchObject({ path: '/p.stackwerk' });
    for (const damaged of [
      'null',
      '{"path":3,"project":null}',
      JSON.stringify({
        path: 3,
        project: (JSON.parse(readFileSync(file, 'utf8')) as { project: unknown }).project,
      }),
    ]) {
      writeFileSync(file, damaged);
      await expect(readRecovery(file)).resolves.toBeNull();
    }
    await writeRecovery(file, null);
    await expect(readRecovery(file)).resolves.toBeNull();
    await writeRecovery(file, null);
  });
});
