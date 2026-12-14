// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { createI18n } from '../i18n';
import { HelpContext, HelpTip } from './HelpTip';

describe('HelpTip', () => {
  it('shows a short explanation and opens the documentation', () => {
    const openHelp = vi.fn();
    render(
      <I18nextProvider i18n={createI18n()}>
        <HelpContext value={openHelp}>
          <HelpTip text="How the methods differ." page="guide/stacking#methods" />
        </HelpContext>
        <HelpTip text="Without a link handler." page="guide" />
      </I18nextProvider>,
    );
    const [first, second] = screen.getAllByTestId('help-tip');
    expect(first).toHaveAttribute('aria-expanded', 'false');
    fireEvent.click(first!);
    expect(screen.getByRole('note')).toHaveTextContent('How the methods differ. Learn more');
    fireEvent.click(screen.getByText('Learn more'));
    expect(openHelp).toHaveBeenCalledWith('guide/stacking#methods');
    fireEvent.click(first!);
    expect(screen.queryByRole('note')).toBeNull();
    // Without a provider the link does nothing.
    fireEvent.click(second!);
    fireEvent.click(screen.getByText('Learn more'));
  });
});
