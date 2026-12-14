// @vitest-environment jsdom
import { act, fireEvent, render, screen } from '@testing-library/react';
import { createRef } from 'react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { createI18n } from '../i18n';
import type { Tile } from './use-workspace';
import { Viewer, type CompareSource, type ViewerHandle } from './Viewer';

describe('Viewer', () => {
  it('shows nothing without a frame or a result', () => {
    render(
      <I18nextProvider i18n={createI18n()}>
        <Viewer
          frame={null}
          frameIndex={0}
          result={null}
          loadTile={vi.fn()}
          contributions={null}
          clipping={false}
          loadFrameTile={vi.fn()}
          compareSources={[]}
          onContributions={vi.fn()}
          onPick={vi.fn()}
          onMenu={vi.fn()}
        />
      </I18nextProvider>,
    );
    expect(screen.getByTestId('viewer-caption')).toHaveTextContent('');
    fireEvent.click(screen.getByText('Fit'));
    expect(screen.getByTestId('viewer-canvas').querySelector('img')).toBeNull();
  });

  it('drops tiles that arrive after the view changed', async () => {
    vi.useFakeTimers();
    const pending: ((tile: Tile) => void)[] = [];
    const loadTile = vi.fn(
      () =>
        new Promise<Tile>((resolve) => {
          pending.push(resolve);
        }),
    );
    const result = {
      width: 1000,
      height: 800,
      method: 'pyramid' as const,
      preview: 'data:p',
      flagged: [],
      fusion: { preset: null, method: 'pyramid' as const },
      full: true,
      id: 1,
      paths: [],
      time: 0,
    };
    render(
      <I18nextProvider i18n={createI18n()}>
        <Viewer
          frame={null}
          frameIndex={0}
          result={result}
          loadTile={loadTile}
          contributions={null}
          clipping={false}
          loadFrameTile={vi.fn()}
          compareSources={[]}
          onContributions={vi.fn()}
          onPick={vi.fn()}
          onMenu={vi.fn()}
        />
      </I18nextProvider>,
    );
    fireEvent.click(screen.getByTestId('actual-size'));
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(loadTile).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByLabelText('Zoom in'));
    await act(async () => {
      pending[0]?.({ x: 0, y: 0, width: 10, height: 10, image: 'data:old' });
      await Promise.resolve();
    });
    expect(screen.queryByTestId('viewer-tile')).toBeNull();
    vi.useRealTimers();
  });

  it('draws the contribution map only where a canvas can be drawn', () => {
    const result = {
      width: 300,
      height: 200,
      method: 'depthmap' as const,
      preview: 'data:p',
      flagged: [],
      fusion: { preset: null, method: 'depthmap' as const },
      full: true,
      id: 1,
      paths: [],
      time: 0,
    };
    const contributions = {
      map: { width: 1, height: 1, frames: 1, values: new Uint16Array(1) },
      failed: false,
      frames: [{ position: 0, name: 'a.tif' }],
    };
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    render(
      <I18nextProvider i18n={createI18n()}>
        <Viewer
          frame={null}
          frameIndex={0}
          result={result}
          loadTile={vi.fn()}
          contributions={contributions}
          clipping={false}
          loadFrameTile={vi.fn()}
          compareSources={[]}
          onContributions={vi.fn()}
          onPick={vi.fn()}
          onMenu={vi.fn()}
        />
      </I18nextProvider>,
    );
    const map = screen.getByTestId<HTMLCanvasElement>('contribution-map');
    expect(map.width).toBe(1);
    expect(screen.getByTestId('contribution-legend')).toHaveTextContent('Frame 1');
  });

  it('shows clipping and actual pixels in a loupe', async () => {
    const calls: { args: unknown[]; resolve: (tile: Tile) => void; reject: () => void }[] = [];
    const loadTile = vi.fn(
      (...args: unknown[]) =>
        new Promise<Tile>((resolve, reject) => {
          calls.push({
            args,
            resolve,
            reject: () => {
              reject(new Error('gone'));
            },
          });
        }),
    );
    const result = {
      width: 1000,
      height: 800,
      method: 'pyramid' as const,
      preview: 'data:p',
      flagged: [],
      fusion: { preset: null, method: 'pyramid' as const },
      full: true,
      id: 1,
      paths: [],
      time: 0,
    };
    const tree = (clipping: boolean, shown = result) => (
      <I18nextProvider i18n={createI18n()}>
        <Viewer
          frame={null}
          frameIndex={0}
          result={shown}
          loadTile={loadTile}
          contributions={null}
          clipping={clipping}
          loadFrameTile={vi.fn()}
          compareSources={[]}
          onContributions={vi.fn()}
          onPick={vi.fn()}
          onMenu={vi.fn()}
        />
      </I18nextProvider>
    );
    const { rerender } = render(tree(true));
    // The whole result with marks replaces the preview.
    expect(calls[0]!.args).toEqual([
      0,
      0,
      1000,
      800,
      2048,
      { id: 1, lossless: false, clipping: true },
    ]);
    await act(async () => {
      calls[0]!.resolve({ x: 0, y: 0, width: 1000, height: 800, image: 'data:marked' });
      await Promise.resolve();
    });
    expect(screen.getByTestId('viewer-image')).toHaveAttribute('src', 'data:marked');

    // Fitted at 75 %: the image starts at x = 25 in the 800 × 600 viewer.
    const canvas = screen.getByTestId('viewer-canvas');
    const toggle = screen.getByTestId('loupe-toggle');
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-pressed', 'true');
    fireEvent.pointerMove(canvas, { clientX: 400, clientY: 300 });
    const loupe = screen.getByTestId('loupe');
    expect(loupe).toHaveTextContent('150 %');
    // 240 CSS pixels at 150 %: 160 image pixels around (500, 400).
    expect(calls[1]!.args).toEqual([
      420,
      320,
      160,
      160,
      960,
      { id: 1, lossless: true, clipping: true },
    ]);
    // One tile at a time: the newest position follows.
    fireEvent.pointerMove(canvas, { clientX: 403, clientY: 300 });
    expect(calls).toHaveLength(2);
    await act(async () => {
      calls[1]!.resolve({ x: 420, y: 320, width: 160, height: 160, image: 'data:loupe' });
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(loupe.querySelector('img')).toHaveAttribute('src', 'data:loupe');
    expect(calls).toHaveLength(3);
    expect(calls[2]!.args[0]).toBe(424);
    await act(async () => {
      calls[2]!.reject();
      await Promise.resolve();
      await Promise.resolve();
    });
    // Without clipping, the tile with marks is not shown.
    rerender(tree(false));
    expect(screen.getByTestId('loupe').querySelector('img')).toBeNull();
    expect(screen.getByTestId('viewer-image')).toHaveAttribute('src', 'data:p');
    // Off the image no loupe; leaving the viewer hides it.
    fireEvent.pointerMove(canvas, { clientX: 5, clientY: 300 });
    expect(screen.queryByTestId('loupe')).toBeNull();
    fireEvent.pointerMove(canvas, { clientX: 400, clientY: 300 });
    expect(screen.getByTestId('loupe')).toBeInTheDocument();
    fireEvent.pointerLeave(canvas);
    expect(screen.queryByTestId('loupe')).toBeNull();
    fireEvent.click(toggle);
    expect(toggle).toHaveAttribute('aria-pressed', 'false');
    // A quick preview has no full-resolution pixels.
    rerender(tree(false, { ...result, full: false }));
    expect(screen.getByTestId('loupe-toggle')).toBeDisabled();
    // Marks that cannot be made, and marks that come too late, are not shown.
    rerender(tree(true, { ...result, preview: 'data:q' }));
    await act(async () => {
      calls.at(-1)!.reject();
      await Promise.resolve();
    });
    expect(screen.getByTestId('viewer-image')).toHaveAttribute('src', 'data:q');
    rerender(tree(true, { ...result, preview: 'data:z' }));
    const late = calls.at(-1)!;
    rerender(tree(false, { ...result, preview: 'data:z' }));
    await act(async () => {
      late.resolve({ x: 0, y: 0, width: 1000, height: 800, image: 'data:late' });
      await Promise.resolve();
    });
    rerender(tree(true, { ...result, preview: 'data:z' }));
    expect(screen.getByTestId('viewer-image')).toHaveAttribute('src', 'data:z');
  });

  it('counts screen pixels on high-density displays', () => {
    const original = window.devicePixelRatio;
    Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: 2 });
    try {
      const result = {
        width: 4000,
        height: 3000,
        method: 'pyramid' as const,
        preview: 'data:p',
        flagged: [],
        fusion: { preset: null, method: 'pyramid' as const },
        full: false,
        id: 1,
        paths: [],
        time: 0,
      };
      render(
        <I18nextProvider i18n={createI18n()}>
          <Viewer
            frame={null}
            frameIndex={0}
            result={result}
            loadTile={vi.fn()}
            contributions={null}
            clipping={false}
            loadFrameTile={vi.fn()}
            compareSources={[]}
            onContributions={vi.fn()}
            onPick={vi.fn()}
            onMenu={vi.fn()}
          />
        </I18nextProvider>,
      );
      // 800 CSS pixels are 1600 screen pixels: 40 % of 4000.
      expect(screen.getByTestId('zoom')).toHaveTextContent('40 %');
      fireEvent.click(screen.getByTestId('actual-size'));
      expect(screen.getByTestId('zoom')).toHaveTextContent('100 %');
      const image = screen.getByTestId('viewer-image');
      expect(image.style.width).toBe('2000px');
      expect(image).not.toHaveClass('viewer__image--pixels');
      fireEvent.click(screen.getByLabelText('Zoom in'));
      expect(screen.getByTestId('zoom')).toHaveTextContent('125 %');
      expect(image).toHaveClass('viewer__image--pixels');
      fireEvent.wheel(screen.getByTestId('viewer-canvas'), { deltaY: 1 });
      expect(screen.getByTestId('zoom')).toHaveTextContent('100 %');
    } finally {
      Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: original });
    }
  });

  it('compares the result with a frame or another result', async () => {
    vi.useFakeTimers();
    interface Pending {
      args: unknown[];
      resolve: (tile: Tile) => void;
      reject: () => void;
    }
    const deferred = (calls: Pending[]) =>
      vi.fn(
        (...args: unknown[]) =>
          new Promise<Tile>((resolve, reject) => {
            calls.push({
              args,
              resolve,
              reject: () => {
                reject(new Error('gone'));
              },
            });
          }),
      );
    const tiles: Pending[] = [];
    const frames: Pending[] = [];
    const loadTile = deferred(tiles);
    const loadFrameTile = deferred(frames);
    const result = {
      id: 1,
      paths: ['/s/a.tif', '/s/b.tif'],
      time: 0,
      width: 1000,
      height: 800,
      method: 'pyramid' as const,
      preview: 'data:p',
      flagged: [],
      fusion: { preset: null, method: 'pyramid' as const },
      full: true,
    };
    const frameSource = (path: string) => ({
      kind: 'frame' as const,
      key: `frame:${path}`,
      label: `Frame · ${path}`,
      path,
      frame: 1,
    });
    const other = {
      kind: 'result' as const,
      key: 'result:7',
      label: 'Weighted',
      result: { ...result, id: 7, preview: 'data:other', method: 'weighted' as const },
    };
    const tree = (sources: CompareSource[], shown = result) => (
      <I18nextProvider i18n={createI18n()}>
        <Viewer
          frame={null}
          frameIndex={0}
          result={shown}
          loadTile={loadTile}
          contributions={null}
          clipping={false}
          loadFrameTile={loadFrameTile}
          compareSources={sources}
          onContributions={vi.fn()}
          onPick={vi.fn()}
          onMenu={vi.fn()}
        />
      </I18nextProvider>
    );
    const { rerender } = render(tree([frameSource('/s/b.tif'), other]));
    const compare = screen.getByTestId('compare');
    expect(screen.queryByTestId('compare-with')).toBeNull();
    fireEvent.change(compare, { target: { value: 'split' } });
    // The frame, aligned like the result, is loaded as a whole first.
    expect(frames[0]!.args).toEqual([
      '/s/b.tif',
      1,
      1,
      { x: 0, y: 0, width: 1000, height: 800 },
      2048,
      false,
    ]);
    expect(screen.queryByTestId('compare-image')).toBeNull();
    await act(async () => {
      frames[0]!.resolve({ x: 0, y: 0, width: 1000, height: 800, image: 'data:frame' });
      await Promise.resolve();
    });
    expect(screen.getByTestId('compare-image')).toHaveAttribute('src', 'data:frame');
    expect(screen.getByTestId('contributions')).toBeDisabled();
    expect(screen.getByTestId('loupe-toggle')).toBeDisabled();

    // The split moves with the keyboard and by dragging.
    const divider = screen.getByTestId('compare-divider');
    expect(divider).toHaveAttribute('aria-valuenow', '50');
    fireEvent.keyDown(divider, { key: 'ArrowRight' });
    expect(divider).toHaveAttribute('aria-valuenow', '55');
    fireEvent.keyDown(divider, { key: 'ArrowLeft' });
    fireEvent.keyDown(divider, { key: 'a' });
    expect(divider).toHaveAttribute('aria-valuenow', '50');
    fireEvent.pointerMove(divider, { clientX: 700 });
    expect(divider).toHaveAttribute('aria-valuenow', '50');
    fireEvent.pointerDown(divider, { clientX: 400, pointerId: 1 });
    fireEvent.pointerMove(divider, { clientX: 480 });
    expect(divider).toHaveAttribute('aria-valuenow', '60');
    fireEvent.pointerMove(divider, { clientX: 2000 });
    expect(divider).toHaveAttribute('aria-valuenow', '95');
    fireEvent.pointerUp(divider);

    // At 100 % both images load their detail.
    fireEvent.click(screen.getByTestId('actual-size'));
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(tiles.at(-1)!.args[5]).toEqual({ id: 1, lossless: true, clipping: false });
    expect(frames.at(-1)!.args.slice(0, 3)).toEqual(['/s/b.tif', 1, 1]);
    await act(async () => {
      frames.at(-1)!.resolve({ x: 100, y: 100, width: 800, height: 600, image: 'data:detail' });
      await Promise.resolve();
    });
    expect(screen.getByTestId('compare-tile')).toHaveAttribute('src', 'data:detail');

    // Another result instead of the frame.
    fireEvent.change(screen.getByTestId('compare-with'), { target: { value: 'result:7' } });
    expect(screen.getByTestId('compare-image')).toHaveAttribute('src', 'data:other');
    act(() => {
      vi.advanceTimersByTime(150);
    });
    expect(tiles.at(-1)!.args[5]).toEqual({ id: 7, lossless: true, clipping: false });

    // Side by side: each image has half the width.
    fireEvent.change(compare, { target: { value: 'side' } });
    expect(screen.getByTestId('compare-panes')).toBeInTheDocument();
    fireEvent.click(screen.getByText('Fit'));
    expect(screen.getByTestId('zoom')).toHaveTextContent('40 %');
    fireEvent.wheel(screen.getByTestId('viewer-canvas'), {
      deltaY: -1,
      clientX: 600,
      clientY: 300,
    });
    expect(screen.getByTestId('zoom')).toHaveTextContent('50 %');

    // A frame that cannot be read, and one that arrives too late.
    fireEvent.change(screen.getByTestId('compare-with'), { target: { value: 'frame:/s/b.tif' } });
    rerender(tree([frameSource('/s/c.tif'), other]));
    await act(async () => {
      frames.at(-1)!.reject();
      await Promise.resolve();
    });
    expect(screen.queryByTestId('compare-image')).toBeNull();
    rerender(tree([frameSource('/s/d.tif'), other]));
    const late = frames.at(-1)!;
    fireEvent.change(compare, { target: { value: 'off' } });
    await act(async () => {
      late.resolve({ x: 0, y: 0, width: 1000, height: 800, image: 'data:late' });
      await Promise.resolve();
    });
    expect(screen.queryByTestId('compare-image')).toBeNull();
    expect(screen.getByTestId('contributions')).toBeEnabled();
    // Without anything to compare with, or with a quick preview, there is no comparison.
    rerender(tree([]));
    expect(compare).toBeDisabled();
    rerender(tree([other], { ...result, full: false }));
    expect(compare).toBeDisabled();
    expect(screen.queryByTestId('viewer-tile')).toBeNull();
    vi.useRealTimers();
  });

  it('runs commands only where they apply', () => {
    const handle = createRef<ViewerHandle>();
    const result = {
      id: 1,
      paths: [],
      time: 0,
      width: 1000,
      height: 800,
      method: 'pyramid' as const,
      preview: 'data:p',
      flagged: [],
      fusion: { preset: null, method: 'pyramid' as const },
      full: true,
    };
    const tree = (shown: typeof result | null) => (
      <I18nextProvider i18n={createI18n()}>
        <Viewer
          ref={handle}
          frame={null}
          frameIndex={0}
          result={shown}
          loadTile={vi.fn(() => new Promise<Tile>(() => undefined))}
          loadFrameTile={vi.fn()}
          contributions={null}
          clipping={false}
          compareSources={[]}
          onContributions={vi.fn()}
          onPick={vi.fn()}
          onMenu={vi.fn()}
        />
      </I18nextProvider>
    );
    const { rerender } = render(tree(null));
    act(() => {
      handle.current!.toggleLoupe();
      handle.current!.cycleCompare();
    });
    expect(screen.getByTestId('loupe-toggle')).toHaveAttribute('aria-pressed', 'false');
    rerender(tree(result));
    // Nothing to compare with.
    act(() => {
      handle.current!.cycleCompare();
    });
    expect(screen.getByTestId('compare')).toHaveValue('off');
  });
});
