import { describe, expect, it } from 'vitest';

import { parseProject, projectFile, projectName } from './project';

const valid = {
  format: 'stackwerk-project',
  version: 1,
  frames: [
    { path: 'a.tif', included: true },
    { path: 'b.tif', included: false },
  ],
  fusion: { preset: null, method: 'weighted' },
  selected: 1,
};

describe('projects', () => {
  it('reads valid projects and keeps the selection inside', () => {
    expect(parseProject(valid)).toEqual({
      frames: valid.frames,
      fusion: { preset: null, method: 'weighted' },
      selected: 1,
    });
    expect(parseProject({ ...valid, selected: 9.7 })?.selected).toBe(1);
    expect(parseProject({ ...valid, selected: -2 })?.selected).toBe(0);
    expect(
      parseProject({ ...valid, fusion: { preset: 'insects', method: 'pyramid' } })?.fusion,
    ).toEqual({ preset: 'insects', method: 'pyramid' });
    expect(projectFile(parseProject(valid)!)).toEqual(valid);
  });

  it.each([
    null,
    [],
    { ...valid, format: 'x' },
    { ...valid, version: 2 },
    { ...valid, frames: 'a.tif' },
    { ...valid, frames: [{ path: '', included: true }] },
    { ...valid, frames: [{ path: 'a.tif' }] },
    { ...valid, frames: ['a.tif'] },
    { ...valid, fusion: { preset: null, method: 'x' } },
    { ...valid, fusion: { preset: 'x', method: 'pyramid' } },
    { ...valid, fusion: null },
    { ...valid, selected: '1' },
  ])('rejects %j', (value) => {
    expect(parseProject(value)).toBeNull();
  });

  it('names projects by their file', () => {
    expect(projectName('/a/Bee.stackwerk')).toBe('Bee');
    expect(projectName('C:\\a\\Bee.stackwerk')).toBe('Bee');
    expect(projectName('Bee.json')).toBe('Bee.json');
  });
});
