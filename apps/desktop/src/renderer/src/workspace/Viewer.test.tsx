// @vitest-environment jsdom
import { act, fireEvent, render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { createI18n } from '../i18n';
import type { Tile } from './use-workspace';
import { Viewer } from './Viewer';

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
          onContributions={vi.fn()}
          onPick={vi.fn()}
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
          onContributions={vi.fn()}
          onPick={vi.fn()}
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
          onContributions={vi.fn()}
          onPick={vi.fn()}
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
          onContributions={vi.fn()}
          onPick={vi.fn()}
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
            onContributions={vi.fn()}
            onPick={vi.fn()}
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
});
