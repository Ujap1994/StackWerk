import { describe, expect, it } from 'vitest';

import {
  currentProject,
  defaultExportPath,
  fraction,
  fusionParams,
  includedPaths,
  INITIAL_STATE,
  isDirty,
  projectKey,
  reduce,
  relativeTo,
  resultFrames,
  sameFusion,
  type Action,
  type Frame,
  type WorkspaceState,
} from './model';

function frame(name: string, path = `/stack/${name}`, sharpness = 1): Omit<Frame, 'included'> {
  return {
    path,
    name,
    width: 10,
    height: 8,
    format: 'TIFF',
    focusDistance: null,
    sharpness,
    thumbnail: 'data:x',
  };
}

function run(actions: Action[], state: WorkspaceState = INITIAL_STATE): WorkspaceState {
  return actions.reduce(reduce, state);
}

const RESULT = {
  id: 1,
  paths: ['/stack/a.tif'],
  time: 0,
  width: 10,
  height: 8,
  method: 'pyramid' as const,
  preview: 'data:p',
  flagged: [],
  fusion: { preset: 'insects' as const, method: 'pyramid' as const },
  full: true,
};

describe('workspace model', () => {
  it('imports frames once and keeps their order', () => {
    const state = run([
      { type: 'importStarted' },
      { type: 'importProgress', progress: { stage: 'import', done: 1, total: 2 } },
      { type: 'imported', frames: [frame('a.tif'), frame('b.tif')] },
    ]);
    expect(state.importing).toBeNull();
    expect(state.frames.map((f) => f.name)).toEqual(['a.tif', 'b.tif']);
    expect(state.frames.every((f) => f.included)).toBe(true);
    const again = run(
      [
        { type: 'rendered', result: RESULT, kept: [1] },
        { type: 'imported', frames: [frame('a.tif')] },
      ],
      state,
    );
    expect(again.frames).toHaveLength(2);
    expect(again.result).toBe(RESULT);
    // New frames keep the results: they are made from other frames.
    const more = reduce(again, { type: 'imported', frames: [frame('c.tif')] });
    expect(more.result).toBe(RESULT);
    expect(includedPaths(more)).toEqual(['/stack/a.tif', '/stack/b.tif', '/stack/c.tif']);
  });

  it('renders, fails, cancels and shows notices', () => {
    const started = run([{ type: 'renderStarted' }]);
    expect(started.rendering).toEqual({ stage: 'order', done: 0, total: 0 });
    const progressing = reduce(started, {
      type: 'renderProgress',
      progress: { stage: 'fuse', done: 2, total: 4 },
    });
    expect(progressing.rendering?.stage).toBe('fuse');
    expect(reduce(progressing, { type: 'rendered', result: RESULT, kept: [] }).result).toBe(RESULT);
    // A new render makes the shown result a preview until it is done.
    const shown = reduce(progressing, { type: 'rendered', result: RESULT, kept: [] });
    expect(shown.history).toEqual([RESULT]);
    const again = reduce(shown, { type: 'renderStarted' });
    expect(again.result).toEqual({ ...RESULT, full: false });
    // A render that ends without a result shows the kept one in full again.
    expect(reduce(again, { type: 'cancelled' }).result).toBe(RESULT);
    expect(reduce(again, { type: 'failed', message: 'x' }).result).toBe(RESULT);
    const preview = { ...RESULT, id: null, preview: 'data:q', full: false };
    const previewed = reduce(again, { type: 'previewed', result: preview });
    expect(previewed.result).toBe(preview);
    expect(reduce(previewed, { type: 'cancelled' }).result).toBe(preview);
    const failed = reduce(progressing, { type: 'failed', message: 'boom' });
    expect([failed.rendering, failed.error, failed.result]).toEqual([null, 'boom', null]);
    expect(reduce(progressing, { type: 'cancelled' }).rendering).toBeNull();
    const noticed = reduce(failed, { type: 'notice', message: 'saved' });
    expect(noticed.notice).toBe('saved');
    expect(reduce(noticed, { type: 'dismiss' })).toMatchObject({ error: null, notice: null });
  });

  it('selects, toggles, moves and clears frames', () => {
    const state = run([
      { type: 'imported', frames: [frame('a'), frame('b'), frame('c')] },
      { type: 'rendered', result: RESULT, kept: [] },
    ]);
    expect(reduce(state, { type: 'select', index: 9 }).selected).toBe(2);
    expect(reduce(state, { type: 'select', index: -3 }).selected).toBe(0);
    const toggled = reduce(state, { type: 'toggle', index: 1 });
    expect(includedPaths(toggled)).toEqual(['/stack/a', '/stack/c']);
    expect(toggled.result).toBe(RESULT);
    const moved = reduce(state, { type: 'move', index: 0, by: 1 });
    expect(moved.frames.map((f) => f.name)).toEqual(['b', 'a', 'c']);
    expect(moved.selected).toBe(1);
    expect(reduce(state, { type: 'move', index: 0, by: -1 })).toBe(state);
    expect(reduce(state, { type: 'move', index: 2, by: 1 })).toBe(state);
    const custom = reduce(state, { type: 'method', method: 'weighted' });
    expect(reduce(custom, { type: 'clear' })).toEqual({ ...INITIAL_STATE, fusion: custom.fusion });
  });

  it('chooses presets and methods', () => {
    expect(sameFusion(RESULT.fusion, { preset: 'insects', method: 'pyramid' })).toBe(true);
    expect(sameFusion(RESULT.fusion, { preset: null, method: 'pyramid' })).toBe(false);
    expect(sameFusion(RESULT.fusion, { preset: 'insects', method: 'weighted' })).toBe(false);
    expect(fusionParams({ preset: null, method: 'weighted' })).toEqual({ method: 'weighted' });
    expect(fusionParams(RESULT.fusion)).toEqual({ method: 'pyramid', preset: 'insects' });
    expect(reduce(INITIAL_STATE, { type: 'preset', preset: 'minerals' }).fusion).toEqual({
      preset: 'minerals',
      method: 'depthmap',
    });
    expect(reduce(INITIAL_STATE, { type: 'method', method: 'weighted' }).fusion).toEqual({
      preset: null,
      method: 'weighted',
    });
  });

  it('suggests export paths and progress fractions', () => {
    expect(defaultExportPath([], 'tif')).toBe('stacked.tif');
    const frames = run([
      { type: 'imported', frames: [frame('DSC1.ARW'), frame('x', 'C:\\Photos\\x')] },
    ]).frames;
    expect(defaultExportPath(frames, 'tif')).toBe('/stack/DSC1-stacked.tif');
    const windows = [{ ...frames[1], included: true } as Frame];
    expect(defaultExportPath(windows, 'png')).toBe('C:\\Photos\\x-stacked.png');
    const excluded = frames.map((f) => ({ ...f, included: false }));
    expect(defaultExportPath(excluded, 'jpg')).toBe('/stack/DSC1-stacked.jpg');
    expect(
      defaultExportPath([{ ...frames[0], name: '.hidden', path: 'rel' } as Frame], 'dng'),
    ).toBe('.hidden-stacked.dng');
    expect(fraction({ stage: 'align', done: 1, total: 4 })).toBe(0.25);
    expect(fraction({ stage: 'align', done: 5, total: 4 })).toBe(1);
    expect(fraction({ stage: 'align', done: 0, total: 0 })).toBe(0);
  });

  it('scales sharpness to the sharpest frame and lists the stack', () => {
    const frames = [frame('a', '/a', 2), frame('b', '/b', 0.5), frame('c', '/c', 1)].map(
      (f, i) => ({ ...f, included: i !== 1 }),
    );
    expect(frames.map(relativeTo(frames))).toEqual([1, 0.25, 0.5]);
    const blank = frames.map((f) => ({ ...f, sharpness: 0 }));
    expect(blank.map(relativeTo(blank))).toEqual([0, 0, 0]);
    expect(resultFrames(frames, ['/c', '/a', '/gone'])).toEqual([
      { position: 2, name: 'c' },
      { position: 0, name: 'a' },
      { position: -1, name: '/gone' },
    ]);
  });

  it('keeps, shows and forgets results', () => {
    const second = { ...RESULT, id: 2, preview: 'data:2' };
    const third = { ...RESULT, id: 3, preview: 'data:3' };
    const state = run([
      { type: 'rendered', result: RESULT, kept: [] },
      { type: 'rendered', result: second, kept: [1] },
      { type: 'rendered', result: third, kept: [1, 2] },
    ]);
    expect(state.history.map((r) => r.id)).toEqual([1, 2, 3]);
    expect(state.result).toBe(third);
    // The engine dropped the oldest.
    expect(reduce(state, { type: 'rendered', result: RESULT, kept: [2, 3] }).history).toEqual([
      second,
      third,
      RESULT,
    ]);
    const shown = reduce(state, { type: 'show', id: 1 });
    expect(shown.result).toBe(RESULT);
    expect(reduce(state, { type: 'show', id: 9 })).toBe(state);
    expect(reduce(shown, { type: 'step', by: 1 }).result).toBe(second);
    expect(reduce(shown, { type: 'step', by: -1 })).toBe(shown);
    expect(reduce(state, { type: 'step', by: 1 })).toBe(state);
    expect(
      reduce(reduce(shown, { type: 'renderStarted' }), { type: 'step', by: 1 }).result,
    ).toEqual({
      ...RESULT,
      full: false,
    });
    expect(
      reduce(reduce(state, { type: 'renderStarted' }), { type: 'show', id: 1 }).result,
    ).toEqual({ ...third, full: false });
    // Forgetting another result keeps the shown one; forgetting the shown
    // one shows the newest left, or nothing.
    expect(reduce(shown, { type: 'forgotten', kept: [1, 3] }).result).toBe(RESULT);
    expect(reduce(shown, { type: 'forgotten', kept: [2] }).result).toBe(second);
    expect(reduce(shown, { type: 'forgotten', kept: [] }).result).toBeNull();
    const preview = reduce(state, {
      type: 'previewed',
      result: { ...RESULT, id: null, full: false },
    });
    expect(reduce(preview, { type: 'forgotten', kept: [] }).result).toBe(preview.result);
  });

  it('restores projects and knows unsaved changes', () => {
    const state = run([{ type: 'imported', frames: [frame('a'), frame('b'), frame('c')] }]);
    expect(isDirty(INITIAL_STATE)).toBe(false);
    expect(isDirty(state)).toBe(true);
    const project = {
      // c is not part of the project; d is not imported.
      frames: [
        { path: '/stack/b', included: false },
        { path: '/stack/a', included: true },
        { path: '/stack/d', included: true },
      ],
      fusion: { preset: null, method: 'depthmap' as const },
      selected: 0,
    };
    const restored = reduce(state, { type: 'restore', project, clean: true });
    expect(restored.frames.map((f) => f.included)).toEqual([true, false, true]);
    expect(restored.selected).toBe(1);
    expect(restored.fusion).toEqual(project.fusion);
    expect(isDirty(restored)).toBe(false);
    expect(currentProject(restored).frames[1]).toEqual({ path: '/stack/b', included: false });
    // Unsaved: a recovered session; a selection that is gone selects the first frame.
    const recovered = reduce(state, {
      type: 'restore',
      project: { ...project, selected: 2 },
      clean: false,
    });
    expect([recovered.selected, isDirty(recovered)]).toEqual([0, true]);
    const saved = reduce(recovered, { type: 'saved', key: projectKey(recovered) });
    expect(isDirty(saved)).toBe(false);
    expect(isDirty(reduce(saved, { type: 'select', index: 2 }))).toBe(true);
  });
});
