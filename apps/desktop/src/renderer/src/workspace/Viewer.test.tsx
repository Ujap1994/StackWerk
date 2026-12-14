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
    };
    render(
      <I18nextProvider i18n={createI18n()}>
        <Viewer
          frame={null}
          frameIndex={0}
          result={result}
          loadTile={loadTile}
          contributions={null}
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
          onContributions={vi.fn()}
          onPick={vi.fn()}
        />
      </I18nextProvider>,
    );
    const map = screen.getByTestId<HTMLCanvasElement>('contribution-map');
    expect(map.width).toBe(1);
    expect(screen.getByTestId('contribution-legend')).toHaveTextContent('Frame 1');
  });
});
