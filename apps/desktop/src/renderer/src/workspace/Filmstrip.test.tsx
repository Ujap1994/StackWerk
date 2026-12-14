// @vitest-environment jsdom
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { createI18n } from '../i18n';
import { Filmstrip } from './Filmstrip';

describe('Filmstrip', () => {
  it('shows tiny contributions as less than one percent', () => {
    const frames = ['a', 'b', 'c'].map((name) => ({
      path: `/${name}`,
      name,
      width: 1,
      height: 1,
      format: 'TIFF',
      focusDistance: null,
      sharpness: 1,
      thumbnail: 'data:x',
      included: true,
    }));
    render(
      <I18nextProvider i18n={createI18n()}>
        <Filmstrip
          frames={frames}
          selected={0}
          disabled={false}
          contributions={[0.996, 0.004, 0]}
          dispatch={vi.fn()}
          onAdd={vi.fn()}
          onMenu={vi.fn()}
        />
      </I18nextProvider>,
    );
    expect(screen.getAllByTestId('frame-meta').map((m) => m.textContent)).toEqual([
      'Sharpness 100 % · share 100 %',
      'Sharpness 100 % · share <1 %',
      'Sharpness 100 % · share 0 %',
    ]);
  });
});
