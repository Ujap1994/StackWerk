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
        <Viewer frame={null} frameIndex={0} result={null} loadTile={vi.fn()} />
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
        <Viewer frame={null} frameIndex={0} result={result} loadTile={loadTile} />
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
});
