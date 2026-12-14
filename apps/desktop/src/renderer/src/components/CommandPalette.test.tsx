// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { describe, expect, it, vi } from 'vitest';

import { createI18n } from '../i18n';
import { CommandPalette, type PaletteEntry } from './CommandPalette';

describe('CommandPalette', () => {
  it('finds, chooses and runs commands', () => {
    const runs = { render: vi.fn(), renderAll: vi.fn(), export: vi.fn() };
    const entries: PaletteEntry[] = [
      { id: 'render', label: 'Render', shortcut: '⌘↩', enabled: true, run: runs.render },
      {
        id: 'renderAll',
        label: 'Render all methods',
        shortcut: null,
        enabled: true,
        run: runs.renderAll,
      },
      { id: 'export', label: 'Export…', shortcut: null, enabled: false, run: runs.export },
    ];
    const onClose = vi.fn();
    render(
      <I18nextProvider i18n={createI18n()}>
        <CommandPalette open entries={entries} onClose={onClose} />
      </I18nextProvider>,
    );
    const search = screen.getByTestId('palette-search');
    const items = () => screen.getAllByTestId('palette-item');
    expect(items().map((i) => i.textContent)).toEqual([
      'Render⌘↩',
      'Render all methods',
      'Export…',
    ]);
    fireEvent.change(search, { target: { value: 'rall' } });
    expect(items().map((i) => i.textContent)).toEqual(['Render all methods']);
    // Export matches best but cannot run now.
    fireEvent.change(search, { target: { value: 'e' } });
    expect(items().map((i) => i.textContent)).toEqual([
      'Export…',
      'Render⌘↩',
      'Render all methods',
    ]);
    fireEvent.keyDown(search, { key: 'ArrowUp' });
    expect(items()[0]).toHaveAttribute('aria-selected', 'true');
    fireEvent.keyDown(search, { key: 'Enter' });
    expect(runs.export).not.toHaveBeenCalled();
    // Arrows move within the list.
    fireEvent.keyDown(search, { key: 'ArrowDown' });
    fireEvent.keyDown(search, { key: 'ArrowDown' });
    fireEvent.keyDown(search, { key: 'ArrowDown' });
    expect(items()[2]).toHaveAttribute('aria-selected', 'true');
    expect(search).toHaveAttribute('aria-activedescendant', 'palette-2');
    fireEvent.keyDown(search, { key: 'a' });
    fireEvent.pointerMove(items()[1]!);
    fireEvent.keyDown(search, { key: 'Enter' });
    expect(runs.render).toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(items()[2]!);
    expect(runs.renderAll).toHaveBeenCalled();
    // Nothing found: nothing to run.
    fireEvent.change(search, { target: { value: 'zzz' } });
    expect(screen.getByText('No matching command')).toBeInTheDocument();
    expect(search).not.toHaveAttribute('aria-activedescendant');
    fireEvent.keyDown(search, { key: 'Enter' });
    expect(onClose).toHaveBeenCalledTimes(2);
    fireEvent.keyDown(search, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(3);
  });
});
