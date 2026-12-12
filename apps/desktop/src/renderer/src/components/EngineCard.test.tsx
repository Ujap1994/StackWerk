// @vitest-environment jsdom
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { ENGINE_INFO, status } from '../../../../test/fake-renderer';
import { createI18n } from '../i18n';
import { EngineCard } from './EngineCard';

describe('EngineCard', () => {
  it('shows debug builds and a missing round trip', () => {
    render(
      <I18nextProvider i18n={createI18n()}>
        <EngineCard
          engine={{
            state: 'ready',
            status: status('running'),
            info: { ...ENGINE_INFO, debug: true },
            roundTripMs: null,
            ping: vi.fn(() => Promise.resolve()),
          }}
        />
      </I18nextProvider>,
    );
    expect(screen.getByText('Debug')).toBeInTheDocument();
    expect(screen.getByTestId('engine-round-trip')).toHaveTextContent('–');
  });
});
