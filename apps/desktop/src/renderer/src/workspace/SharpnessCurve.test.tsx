// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { createI18n } from '../i18n';
import { SharpnessCurve } from './SharpnessCurve';

describe('SharpnessCurve', () => {
  it('puts a single frame in the middle', () => {
    const onSelect = vi.fn();
    render(
      <I18nextProvider i18n={createI18n()}>
        <SharpnessCurve values={[1]} included={[true]} selected={0} onSelect={onSelect} />
      </I18nextProvider>,
    );
    expect(screen.getByTestId('curve-selected')).toHaveAttribute('x1', '50');
    fireEvent.click(screen.getByRole('img'));
    expect(onSelect).toHaveBeenCalledWith(0);
  });
});
