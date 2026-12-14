import type { MenuItemConstructorOptions } from 'electron';

import type { MenuAction } from '@shared/api';
import { LANGUAGES, type LanguageSetting, type Translate } from '@shared/i18n';
import { LINKS } from '@shared/links';

export interface MenuOptions {
  readonly t: Translate;
  readonly isMac: boolean;
  readonly isPackaged: boolean;
  /** The current language setting (checked in the Language menu). */
  readonly language: LanguageSetting;
  /** Project files for Open Recent, newest first. */
  readonly recent: readonly string[];
  readonly onAction: (action: MenuAction) => void;
  readonly onOpenRecent: (path: string) => void;
  readonly onClearRecent: () => void;
  readonly onLanguage: (language: LanguageSetting) => void;
  readonly onOpenUrl: (url: string) => void;
}

const separator: MenuItemConstructorOptions = { type: 'separator' };

/** The native application menu, translated into the UI language. */
export function buildMenuTemplate(options: MenuOptions): MenuItemConstructorOptions[] {
  const { t, isMac, isPackaged, language, recent, onAction, onLanguage, onOpenUrl } = options;
  const action = (label: string, name: MenuAction, accelerator?: string) => ({
    label,
    ...(accelerator === undefined ? {} : { accelerator }),
    click: () => {
      onAction(name);
    },
  });
  const link = (label: string, url: string) => ({
    label,
    click: () => {
      onOpenUrl(url);
    },
  });
  const languageItem = (label: string, value: LanguageSetting): MenuItemConstructorOptions => ({
    label,
    type: 'radio',
    checked: language === value,
    click: () => {
      onLanguage(value);
    },
  });

  const appMenu: MenuItemConstructorOptions = {
    label: t('app.name'),
    submenu: [
      action(t('menu.about'), 'about'),
      separator,
      action(t('menu.settings'), 'settings', 'CmdOrCtrl+,'),
      separator,
      { label: t('menu.services'), role: 'services' },
      separator,
      { label: t('menu.hide'), role: 'hide' },
      { label: t('menu.hideOthers'), role: 'hideOthers' },
      { label: t('menu.showAll'), role: 'unhide' },
      separator,
      { label: t('menu.quit'), role: 'quit' },
    ],
  };

  const recentMenu: MenuItemConstructorOptions = {
    label: t('menu.openRecent'),
    submenu:
      recent.length === 0
        ? [{ label: t('menu.noRecent'), enabled: false }]
        : [
            ...recent.map((path) => ({
              label: path,
              click: () => {
                options.onOpenRecent(path);
              },
            })),
            separator,
            {
              label: t('menu.clearRecent'),
              click: () => {
                options.onClearRecent();
              },
            },
          ],
  };
  const projectItems: MenuItemConstructorOptions[] = [
    action(t('menu.newProject'), 'newProject', 'CmdOrCtrl+N'),
    action(t('menu.openProject'), 'openProject', 'CmdOrCtrl+O'),
    recentMenu,
    separator,
    action(t('menu.saveProject'), 'saveProject', 'CmdOrCtrl+S'),
    action(t('menu.saveProjectAs'), 'saveProjectAs', 'CmdOrCtrl+Shift+S'),
    separator,
  ];
  const fileMenu: MenuItemConstructorOptions = {
    label: t('menu.file'),
    submenu: isMac
      ? [...projectItems, { label: t('menu.closeWindow'), role: 'close' }]
      : [
          ...projectItems,
          action(t('menu.settings'), 'settings', 'CmdOrCtrl+,'),
          separator,
          { label: t('menu.closeWindow'), role: 'close' },
          { label: t('menu.exit'), role: 'quit' },
        ],
  };

  const editMenu: MenuItemConstructorOptions = {
    label: t('menu.edit'),
    submenu: [
      { label: t('menu.undo'), role: 'undo' },
      { label: t('menu.redo'), role: 'redo' },
      separator,
      { label: t('menu.cut'), role: 'cut' },
      { label: t('menu.copy'), role: 'copy' },
      { label: t('menu.paste'), role: 'paste' },
      { label: t('menu.selectAll'), role: 'selectAll' },
    ],
  };

  const developerItems: MenuItemConstructorOptions[] = isPackaged
    ? []
    : [
        { label: t('menu.reload'), role: 'reload' },
        { label: t('menu.toggleDevTools'), role: 'toggleDevTools' },
        separator,
      ];

  const viewMenu: MenuItemConstructorOptions = {
    label: t('menu.view'),
    submenu: [
      {
        label: t('menu.language'),
        submenu: [
          languageItem(t('menu.languageSystem'), 'system'),
          separator,
          ...LANGUAGES.map((code) => languageItem(t(`languages.${code}`), code)),
        ],
      },
      separator,
      ...developerItems,
      { label: t('menu.actualSize'), role: 'resetZoom' },
      { label: t('menu.zoomIn'), role: 'zoomIn' },
      { label: t('menu.zoomOut'), role: 'zoomOut' },
      separator,
      { label: t('menu.fullScreen'), role: 'togglefullscreen' },
    ],
  };

  const windowMenu: MenuItemConstructorOptions = {
    label: t('menu.window'),
    submenu: isMac
      ? [
          { label: t('menu.minimize'), role: 'minimize' },
          { label: t('menu.zoom'), role: 'zoom' },
          separator,
          { label: t('menu.front'), role: 'front' },
        ]
      : [{ label: t('menu.minimize'), role: 'minimize' }],
  };

  const helpMenu: MenuItemConstructorOptions = {
    label: t('menu.help'),
    role: 'help',
    submenu: [
      link(t('menu.documentation'), LINKS.documentation),
      link(t('menu.releaseNotes'), LINKS.releases),
      link(t('menu.reportIssue'), LINKS.issues),
      separator,
      action(t('menu.disclaimer'), 'disclaimer'),
      ...(isMac ? [] : [separator, action(t('menu.about'), 'about')]),
    ],
  };

  return [...(isMac ? [appMenu] : []), fileMenu, editMenu, viewMenu, windowMenu, helpMenu];
}
