import { describe, expect, it } from 'vitest';

import {
  COMMANDS,
  commandFor,
  DEFAULT_SHORTCUTS,
  effectiveShortcuts,
  formatShortcut,
  isMacPlatform,
  isMenuCommand,
  isShortcut,
  matchScore,
  RESERVED_SHORTCUTS,
  shortcutOf,
} from './commands';

const press = (
  key: string,
  modifiers: Partial<Record<'ctrl' | 'meta' | 'alt' | 'shift', boolean>> = {},
) => ({
  key,
  ctrlKey: modifiers.ctrl ?? false,
  metaKey: modifiers.meta ?? false,
  altKey: modifiers.alt ?? false,
  shiftKey: modifiers.shift ?? false,
});

describe('commands', () => {
  it('turns key presses into shortcuts', () => {
    expect(shortcutOf(press('k', { meta: true }), true)).toBe('Mod+K');
    expect(shortcutOf(press('k', { ctrl: true }), false)).toBe('Mod+K');
    // The other platform key is kept apart.
    expect(shortcutOf(press('k', { ctrl: true }), true)).toBe('Ctrl+K');
    expect(shortcutOf(press('k', { meta: true }), false)).toBe('Meta+K');
    expect(shortcutOf(press('I', { meta: true, shift: true }), true)).toBe('Mod+Shift+I');
    expect(shortcutOf(press('Enter', { shift: true, alt: true }), false)).toBe('Alt+Shift+Enter');
    // A typed character already contains Shift.
    expect(shortcutOf(press('+', { shift: true }), false)).toBe('+');
    expect(shortcutOf(press('+', { ctrl: true, shift: true }), false)).toBe('Mod++');
    expect(shortcutOf(press('Shift', { shift: true }), false)).toBeNull();
    expect(shortcutOf(press('.'), true)).toBe('.');
  });

  it('shows shortcuts the way each system writes them', () => {
    expect(formatShortcut('Mod+Shift+I', true)).toBe('⌘⇧I');
    expect(formatShortcut('Mod+Shift+I', false)).toBe('Ctrl+Shift+I');
    expect(formatShortcut('Ctrl+Alt+Enter', true)).toBe('⌃⌥↩');
    expect(formatShortcut('Escape', false)).toBe('Esc');
    expect(formatShortcut('Mod++', false)).toBe('Ctrl++');
    expect(formatShortcut('Mod++', true)).toBe('⌘+');
    expect(formatShortcut('ArrowLeft', true)).toBe('←');
    expect(formatShortcut('ArrowDown', false)).toBe('↓');
    expect(formatShortcut(' ', false)).toBe('Space');
  });

  it('checks shortcuts from settings files', () => {
    for (const valid of ['L', 'Mod+K', 'Mod+Shift+Enter', 'Mod++', ',', 'F1', 'Alt+ArrowLeft']) {
      expect(isShortcut(valid), valid).toBe(true);
    }
    for (const invalid of [3, '', 'Mod+', 'Hyper+K', 'Mod+K+L', 'Mod+enter']) {
      expect(isShortcut(invalid), String(invalid)).toBe(false);
    }
    // Every default is valid, unique and free.
    const defaults = COMMANDS.map((id) => DEFAULT_SHORTCUTS[id]).filter((s) => s !== null);
    expect(defaults.every(isShortcut)).toBe(true);
    expect(new Set(defaults).size).toBe(defaults.length);
    expect(defaults.filter((s) => RESERVED_SHORTCUTS.includes(s))).toEqual([]);
  });

  it('applies changed shortcuts', () => {
    const shortcuts = effectiveShortcuts({ loupe: 'Mod+L', clipping: null });
    expect(commandFor(shortcuts, 'Mod+L')).toBe('loupe');
    expect(commandFor(shortcuts, 'L')).toBeUndefined();
    expect(shortcuts.clipping).toBeNull();
    expect(commandFor(shortcuts, 'F')).toBe('fit');
  });

  it('finds commands by letters in order', () => {
    expect(matchScore('Render all methods', 'ram')).toBe(0 + 6 + 3);
    expect(matchScore('Render', 'ren')).toBe(0);
    expect(matchScore('Export…', 'exp')).toBe(0);
    expect(matchScore('Show clipping', 'zz')).toBeNull();
    expect(matchScore('Zoom in', 'z i')).toBe(4);
    expect(matchScore('Anything', '')).toBe(0);
  });

  it('knows the platform and the menu commands', () => {
    expect(isMacPlatform('Mozilla/5.0 (Macintosh; Intel Mac OS X 15_0)')).toBe(true);
    expect(isMacPlatform('Mozilla/5.0 (Windows NT 10.0; Win64; x64)')).toBe(false);
    expect(isMenuCommand('saveProject')).toBe(true);
    expect(isMenuCommand('loupe')).toBe(false);
  });
});
