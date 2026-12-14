import type { MenuItemConstructorOptions } from 'electron';
import { describe, expect, it, vi } from 'vitest';

import { createTranslator } from '@shared/i18n';
import { LINKS } from '@shared/links';

import { buildMenuTemplate, type MenuOptions } from './menu';

function build(
  overrides: Partial<
    Omit<MenuOptions, 'onAction' | 'onLanguage' | 'onOpenUrl' | 'onOpenRecent' | 'onClearRecent'>
  > = {},
) {
  const onAction = vi.fn();
  const onLanguage = vi.fn();
  const onOpenUrl = vi.fn();
  const onOpenRecent = vi.fn();
  const onClearRecent = vi.fn();
  const template = buildMenuTemplate({
    t: createTranslator('en'),
    isMac: true,
    isPackaged: true,
    language: 'system',
    recent: [],
    onAction,
    onLanguage,
    onOpenUrl,
    onOpenRecent,
    onClearRecent,
    ...overrides,
  });
  return { template, onAction, onLanguage, onOpenUrl, onOpenRecent, onClearRecent };
}

function items(menu: MenuItemConstructorOptions | undefined): MenuItemConstructorOptions[] {
  return (menu?.submenu ?? []) as MenuItemConstructorOptions[];
}

function find(template: MenuItemConstructorOptions[], path: string[]): MenuItemConstructorOptions {
  let level = template;
  let found: MenuItemConstructorOptions | undefined;
  for (const label of path) {
    found = level.find((item) => item.label === label);
    if (found === undefined) {
      throw new Error(`no menu item ${label}`);
    }
    level = items(found);
  }
  return found!;
}

function click(item: MenuItemConstructorOptions): void {
  (item.click as () => void)();
}

describe('application menu', () => {
  it('has the macOS layout with an app menu', () => {
    const { template } = build();
    expect(template.map((menu) => menu.label)).toEqual([
      'StackWerk',
      'File',
      'Edit',
      'View',
      'Window',
      'Help',
    ]);
    expect(items(template[1]).at(-1)?.role).toBe('close');
    expect(items(template[4]).map((item) => item.role)).toEqual([
      'minimize',
      'zoom',
      undefined,
      'front',
    ]);
  });

  it('has the Windows and Linux layout without an app menu', () => {
    const { template, onAction } = build({ isMac: false });
    expect(template.map((menu) => menu.label)).toEqual(['File', 'Edit', 'View', 'Window', 'Help']);
    click(find(template, ['File', 'Settings…']));
    click(find(template, ['Help', 'About StackWerk']));
    expect(onAction.mock.calls).toEqual([['settings'], ['about']]);
    expect(items(template[3]).map((item) => item.role)).toEqual(['minimize']);
  });

  it('sends menu actions to the UI', () => {
    const { template, onAction } = build();
    click(find(template, ['StackWerk', 'About StackWerk']));
    click(find(template, ['StackWerk', 'Settings…']));
    click(find(template, ['Help', 'Pre-release Notice']));
    expect(onAction.mock.calls).toEqual([['about'], ['settings'], ['disclaimer']]);
    expect(find(template, ['StackWerk', 'Settings…']).accelerator).toBe('CmdOrCtrl+,');
  });

  it('opens, saves and remembers projects', () => {
    const { template, onAction, onOpenRecent, onClearRecent } = build({
      recent: ['/p/Bee.stackwerk', '/p/Moss.stackwerk'],
    });
    for (const label of ['New Project', 'Open Project…', 'Save Project', 'Save Project As…']) {
      click(find(template, ['File', label]));
    }
    expect(onAction.mock.calls).toEqual([
      ['newProject'],
      ['openProject'],
      ['saveProject'],
      ['saveProjectAs'],
    ]);
    expect(find(template, ['File', 'Save Project As…']).accelerator).toBe('CmdOrCtrl+Shift+S');
    click(find(template, ['File', 'Open Recent', '/p/Moss.stackwerk']));
    click(find(template, ['File', 'Open Recent', 'Clear Menu']));
    expect(onOpenRecent).toHaveBeenCalledWith('/p/Moss.stackwerk');
    expect(onClearRecent).toHaveBeenCalled();
    const empty = items(find(build().template, ['File', 'Open Recent']));
    expect(empty).toEqual([{ label: 'No Recent Projects', enabled: false }]);
  });

  it('opens the project pages', () => {
    const { template, onOpenUrl } = build();
    click(find(template, ['Help', 'Documentation']));
    click(find(template, ['Help', 'Release Notes']));
    click(find(template, ['Help', 'Report an Issue']));
    expect(onOpenUrl.mock.calls).toEqual([[LINKS.documentation], [LINKS.releases], [LINKS.issues]]);
  });

  it('switches the language and checks the current one', () => {
    const { template, onLanguage } = build({ language: 'de' });
    const language = find(template, ['View', 'Language']);
    expect(items(language).map((item) => [item.label, item.checked])).toEqual([
      ['System Language', false],
      [undefined, undefined],
      ['English', false],
      ['Deutsch', true],
    ]);
    click(find(template, ['View', 'Language', 'English']));
    click(find(template, ['View', 'Language', 'System Language']));
    expect(onLanguage.mock.calls).toEqual([['en'], ['system']]);
  });

  it('offers developer tools only in development builds', () => {
    const roles = (packaged: boolean) =>
      items(find(build({ isPackaged: packaged }).template, ['View'])).map((item) => item.role);
    expect(roles(true)).not.toContain('toggleDevTools');
    expect(roles(false)).toContain('toggleDevTools');
  });

  it('is translated', () => {
    const { template } = build({ t: createTranslator('de') });
    expect(template.map((menu) => menu.label)).toEqual([
      'StackWerk',
      'Ablage',
      'Bearbeiten',
      'Darstellung',
      'Fenster',
      'Hilfe',
    ]);
  });
});
