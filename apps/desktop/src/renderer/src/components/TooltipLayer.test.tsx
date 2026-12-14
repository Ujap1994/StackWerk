// @vitest-environment jsdom
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { effectiveShortcuts } from '@shared/commands';

import { TOOLTIP_DELAY, TooltipLayer } from './TooltipLayer';

describe('TooltipLayer', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it('explains elements when the pointer rests or the keyboard focuses them', () => {
    render(
      <>
        <TooltipLayer shortcuts={effectiveShortcuts({ loupe: 'G' })} />
        <button type="button" data-tip="Show the actual pixels" data-tip-command="loupe">
          <span data-testid="inside">Loupe</span>
        </button>
        <button type="button" data-tip="Settings" data-tip-command="settings">
          Settings
        </button>
        <button type="button" data-tip="Earlier">
          Up
        </button>
        <button type="button">Plain</button>
      </>,
    );
    const rest = (element: Element) => {
      fireEvent.pointerOver(element);
      act(() => {
        vi.advanceTimersByTime(TOOLTIP_DELAY);
      });
    };
    rest(screen.getByTestId('inside'));
    expect(screen.getByTestId('tooltip')).toHaveTextContent('Show the actual pixelsG');
    // Moving to an element without a tooltip hides it.
    fireEvent.pointerOver(screen.getByText('Plain'));
    expect(screen.queryByTestId('tooltip')).toBeNull();
    fireEvent.pointerOver(document);
    rest(screen.getByText('Settings'));
    expect(screen.getByTestId('tooltip')).toHaveTextContent(/^Settings(Ctrl|⌘)/);
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId('tooltip')).toBeNull();
    // The keyboard: at once; Escape and leaving hide it.
    fireEvent.focusIn(screen.getByText('Up'));
    expect(screen.getByTestId('tooltip')).toHaveTextContent('Earlier');
    fireEvent.keyDown(document, { key: 'a' });
    expect(screen.getByTestId('tooltip')).toBeInTheDocument();
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(screen.queryByTestId('tooltip')).toBeNull();
    fireEvent.focusIn(screen.getByText('Up'));
    fireEvent.focusOut(screen.getByText('Up'));
    expect(screen.queryByTestId('tooltip')).toBeNull();
    fireEvent.focusIn(screen.getByText('Plain'));
    expect(screen.queryByTestId('tooltip')).toBeNull();
  });
});
