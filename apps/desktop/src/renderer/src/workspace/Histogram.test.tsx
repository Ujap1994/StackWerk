// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { createI18n } from '../i18n';
import { clippedPercent, Histogram, histogramPath } from './Histogram';

describe('Histogram', () => {
  it('draws areas and lines scaled to the tallest bin', () => {
    expect(histogramPath([0, 4, 16], 16, true)).toBe('M0,64L0,64.0L1,32.0L2,0.0L255,64Z');
    expect(histogramPath([0, 4, 16], 16, false)).toBe('M0,64.0L1,32.0L2,0.0');
    expect(histogramPath([0, 0], 0, false)).toBe('M0,64.0L1,64.0');
  });

  it('reports clipped shares', () => {
    expect(clippedPercent(1, 10_000)).toBe('<0.1');
    expect(clippedPercent(0, 10_000)).toBe('0.0');
    expect(clippedPercent(250, 1000)).toBe('25.0');
    expect(clippedPercent(0, 0)).toBe('0.0');
  });

  it('shows the channels and switches clipping', () => {
    const onClipping = vi.fn();
    const bins = Array.from({ length: 256 }, (_, i) => i);
    const { rerender } = render(
      <I18nextProvider i18n={createI18n()}>
        <Histogram data={null} clipping={false} disabled={false} onClipping={onClipping} />
      </I18nextProvider>,
    );
    expect(screen.getByRole('img').querySelectorAll('path')).toHaveLength(0);
    expect(screen.queryByTestId('clipped')).toBeNull();
    fireEvent.click(screen.getByTestId('clipping'));
    expect(onClipping).toHaveBeenCalledWith(true);
    const data = {
      red: bins,
      green: bins,
      blue: bins,
      luminance: bins,
      highlights: 5,
      shadows: 0,
      pixels: 100,
    };
    rerender(
      <I18nextProvider i18n={createI18n()}>
        <Histogram data={data} clipping disabled onClipping={onClipping} />
      </I18nextProvider>,
    );
    expect(screen.getByRole('img').querySelectorAll('path')).toHaveLength(4);
    expect(screen.getByTestId('clipped')).toHaveTextContent('Highlights 5.0 % · shadows 0.0 %');
    expect(screen.getByTestId('clipping')).toBeDisabled();
  });
});
