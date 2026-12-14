// @vitest-environment jsdom
import { fireEvent, render, screen } from '@testing-library/react';
import type { KeyboardEvent, MouseEvent } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { ContextMenu, isMenuKey, menuPosition, type MenuItem } from './ContextMenu';

describe('ContextMenu', () => {
  it('runs commands with the mouse and the keyboard', () => {
    const runs = [vi.fn(), vi.fn(), vi.fn()];
    const items: MenuItem[] = [
      { label: 'Fit', shortcut: 'F', enabled: true, run: runs[0]! },
      { label: 'Export…', shortcut: null, enabled: false, run: runs[1]!, separated: true },
      { label: 'Loupe', shortcut: null, enabled: true, run: runs[2]! },
    ];
    const onClose = vi.fn();
    const { rerender } = render(
      <ContextMenu request={{ x: 5000, y: 10, items }} onClose={onClose} />,
    );
    const menu = screen.getByTestId('context-menu');
    // Kept inside the window (1024 wide in tests).
    expect(menu.style.left).toBe(`${1024 - 260}px`);
    expect(menu.querySelectorAll('hr')).toHaveLength(1);
    const buttons = screen.getAllByRole('menuitem');
    expect(buttons[0]).toHaveFocus();
    expect(buttons[0]).toHaveTextContent('FitF');
    expect(buttons[1]).toBeDisabled();
    // Arrows skip disabled commands and wrap around.
    fireEvent.keyDown(menu, { key: 'ArrowDown' });
    expect(buttons[2]).toHaveFocus();
    fireEvent.keyDown(menu, { key: 'ArrowDown' });
    expect(buttons[0]).toHaveFocus();
    fireEvent.keyDown(menu, { key: 'ArrowUp' });
    expect(buttons[2]).toHaveFocus();
    fireEvent.keyDown(menu, { key: 'a' });
    fireEvent.click(buttons[2]!);
    expect(runs[2]).toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(menu, { key: 'Escape' });
    fireEvent.keyDown(menu, { key: 'Tab' });
    // A click or a right-click beside the menu closes it; one inside does not.
    fireEvent.pointerDown(menu);
    expect(onClose).toHaveBeenCalledTimes(3);
    fireEvent.pointerDown(screen.getByTestId('context-backdrop'));
    fireEvent.contextMenu(screen.getByTestId('context-backdrop'));
    expect(onClose).toHaveBeenCalledTimes(5);
    rerender(<ContextMenu request={null} onClose={onClose} />);
    expect(screen.queryByTestId('context-menu')).toBeNull();
  });

  it('opens at the pointer or below the focused element', () => {
    const target = {
      getBoundingClientRect: () => ({ left: 100, bottom: 40 }),
    } as unknown as HTMLElement;
    const mouse = { clientX: 30, clientY: 20, currentTarget: target } as MouseEvent<HTMLElement>;
    expect(menuPosition(mouse)).toEqual({ x: 30, y: 20 });
    const keyboard = { key: 'ContextMenu', currentTarget: target } as KeyboardEvent<HTMLElement>;
    expect(menuPosition(keyboard)).toEqual({ x: 108, y: 40 });
    const origin = { clientX: 0, clientY: 0, currentTarget: target } as MouseEvent<HTMLElement>;
    expect(menuPosition(origin)).toEqual({ x: 108, y: 40 });
    expect(isMenuKey(keyboard)).toBe(true);
    expect(isMenuKey({ key: 'F10', shiftKey: true } as KeyboardEvent<HTMLElement>)).toBe(true);
    expect(isMenuKey({ key: 'F10', shiftKey: false } as KeyboardEvent<HTMLElement>)).toBe(false);
  });
});
