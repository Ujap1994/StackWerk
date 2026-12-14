// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import type { CommandId } from '@shared/commands';

import { createI18n } from '../i18n';
import { ShortcutSettings } from './ShortcutSettings';

type Changes = Partial<Record<CommandId, string | null>>;

function Harness({ onChange }: { onChange: (changes: Changes) => void }) {
  const [changes, setChanges] = useState<Changes>({});
  return (
    <ShortcutSettings
      changes={changes}
      onChange={(next) => {
        setChanges(next);
        onChange(next);
      }}
    />
  );
}

describe('ShortcutSettings', () => {
  it('records, moves, removes and restores shortcuts', () => {
    const onChange = vi.fn();
    render(
      <I18nextProvider i18n={createI18n()}>
        <Harness onChange={onChange} />
      </I18nextProvider>,
    );
    const loupe = screen.getByTestId('shortcut-loupe');
    const message = screen.getByTestId('shortcut-message');
    expect(loupe).toHaveTextContent('L');
    expect(screen.getByTestId('shortcuts-reset')).toBeDisabled();
    // Keys only count while recording.
    fireEvent.keyDown(loupe, { key: 'q' });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.click(loupe);
    expect(loupe).toHaveTextContent('Press keys…');
    // A modifier alone waits; Escape keeps the shortcut.
    fireEvent.keyDown(loupe, { key: 'Shift', shiftKey: true });
    fireEvent.keyDown(loupe, { key: 'Escape' });
    expect(loupe).toHaveTextContent('L');
    // The menu's shortcuts stay the menu's.
    fireEvent.click(loupe);
    fireEvent.keyDown(loupe, { key: 's', ctrlKey: true });
    expect(message).toHaveTextContent('Ctrl+S belongs to the menu or the system.');
    fireEvent.keyDown(loupe, { key: 'g' });
    expect(onChange).toHaveBeenLastCalledWith({ loupe: 'G' });
    expect(loupe).toHaveTextContent('G');
    // Another command's shortcut moves here.
    fireEvent.click(loupe);
    fireEvent.keyDown(loupe, { key: 'f' });
    expect(onChange).toHaveBeenLastCalledWith({ loupe: 'F', fit: null });
    expect(message).toHaveTextContent('F was taken from “Fit in window”.');
    expect(screen.getByTestId('shortcut-fit')).toHaveTextContent('None');
    // Its own shortcut again changes nothing else.
    fireEvent.click(loupe);
    fireEvent.keyDown(loupe, { key: 'f' });
    expect(message).toHaveTextContent('Click a shortcut');
    // Backspace removes it; leaving the button stops recording.
    fireEvent.click(loupe);
    fireEvent.keyDown(loupe, { key: 'Backspace' });
    expect(loupe).toHaveTextContent('None');
    fireEvent.click(loupe);
    fireEvent.blur(loupe);
    expect(loupe).toHaveTextContent('None');
    fireEvent.click(screen.getByTestId('shortcuts-reset'));
    expect(onChange).toHaveBeenLastCalledWith({});
    expect(loupe).toHaveTextContent('L');
  });
});
