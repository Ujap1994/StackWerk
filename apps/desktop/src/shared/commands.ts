/**
 * Commands of the workspace and their keyboard shortcuts. A shortcut is
 * written as modifiers and a key joined by `+`, for example `Mod+K`,
 * `Shift+Enter` or `L`; `Mod` is ⌘ on macOS and Ctrl elsewhere.
 */

/** Commands whose shortcuts the user can change. */
export const COMMANDS = [
  'palette',
  'openFiles',
  'openFolder',
  'render',
  'renderAll',
  'cancel',
  'export',
  'fit',
  'actualSize',
  'zoomIn',
  'zoomOut',
  'loupe',
  'contributions',
  'clipping',
  'compare',
  'previousFrame',
  'nextFrame',
  'toggleFrame',
  'previousResult',
  'nextResult',
  'help',
] as const;
export type CommandId = (typeof COMMANDS)[number];

/** Commands of the native menu: shown in the palette, shortcuts fixed. */
export const MENU_COMMANDS = [
  'newProject',
  'openProject',
  'saveProject',
  'saveProjectAs',
  'settings',
  'about',
  'disclaimer',
] as const;
export type MenuCommandId = (typeof MENU_COMMANDS)[number];

/** Whether a command belongs to the native menu. */
export function isMenuCommand(id: CommandId | MenuCommandId): id is MenuCommandId {
  return (MENU_COMMANDS as readonly string[]).includes(id);
}

export const DEFAULT_SHORTCUTS: Readonly<Record<CommandId, string | null>> = {
  palette: 'Mod+K',
  openFiles: 'Mod+I',
  openFolder: 'Mod+Shift+I',
  render: 'Mod+Enter',
  renderAll: 'Mod+Shift+Enter',
  cancel: 'Escape',
  export: 'Mod+E',
  fit: 'F',
  actualSize: '1',
  zoomIn: '=',
  zoomOut: '-',
  loupe: 'L',
  contributions: 'C',
  clipping: 'H',
  compare: 'V',
  previousFrame: ',',
  nextFrame: '.',
  toggleFrame: 'X',
  previousResult: '[',
  nextResult: ']',
  help: 'F1',
};

export const MENU_SHORTCUTS: Readonly<Record<MenuCommandId, string | null>> = {
  newProject: 'Mod+N',
  openProject: 'Mod+O',
  saveProject: 'Mod+S',
  saveProjectAs: 'Mod+Shift+S',
  settings: 'Mod+,',
  about: null,
  disclaimer: null,
};

/** Shortcuts the user may not take: the native menu's and the system's. */
export const RESERVED_SHORTCUTS: readonly string[] = [
  ...Object.values(MENU_SHORTCUTS).filter((s) => s !== null),
  'Mod+Q',
  'Mod+W',
  'Mod+C',
  'Mod+V',
  'Mod+X',
  'Mod+A',
  'Mod+Z',
  'Mod+Shift+Z',
  'Mod+0',
  'Mod+=',
  'Mod+-',
  'Tab',
  'Shift+Tab',
  'Enter',
  ' ',
];

/** What a key event carries. */
export interface KeyPress {
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly metaKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
}

/** Keys that are modifiers on their own. */
const MODIFIER_KEYS = ['Control', 'Meta', 'Alt', 'Shift', 'AltGraph', 'CapsLock'];

/**
 * The shortcut of a key press, or `null` for a modifier on its own. Letters
 * are upper case; Shift is only written for keys whose character does not
 * already carry it (letters, named keys).
 */
export function shortcutOf(press: KeyPress, isMac: boolean): string | null {
  if (MODIFIER_KEYS.includes(press.key)) {
    return null;
  }
  const key = press.key.length === 1 ? press.key.toUpperCase() : press.key;
  // A typed character such as `+` or `?` already contains Shift.
  const shifted = press.shiftKey && (key.length > 1 || /^[A-Z]$/.test(key));
  const mod = isMac ? press.metaKey : press.ctrlKey;
  const other = isMac ? press.ctrlKey : press.metaKey;
  const parts = [
    mod ? 'Mod' : null,
    other ? (isMac ? 'Ctrl' : 'Meta') : null,
    press.altKey ? 'Alt' : null,
    shifted ? 'Shift' : null,
    key,
  ];
  return parts.filter((p) => p !== null).join('+');
}

const MAC_SYMBOLS: Readonly<Record<string, string>> = {
  Mod: '⌘',
  Ctrl: '⌃',
  Alt: '⌥',
  Shift: '⇧',
  Enter: '↩',
  Escape: 'Esc',
  ArrowLeft: '←',
  ArrowRight: '→',
  ArrowUp: '↑',
  ArrowDown: '↓',
};

const NAMES: Readonly<Record<string, string>> = {
  Mod: 'Ctrl',
  Escape: 'Esc',
  ArrowLeft: '←',
  ArrowRight: '→',
  ArrowUp: '↑',
  ArrowDown: '↓',
  ' ': 'Space',
};

/** A shortcut as people read it: `⌘⇧I` on macOS, `Ctrl+Shift+I` elsewhere. */
export function formatShortcut(shortcut: string, isMac: boolean): string {
  // `+` on its own is a key, not a separator.
  const parts = shortcut.endsWith('++')
    ? [...shortcut.slice(0, -2).split('+'), '+']
    : shortcut.split('+');
  return isMac
    ? parts.map((p) => MAC_SYMBOLS[p] ?? p).join('')
    : parts.map((p) => NAMES[p] ?? p).join('+');
}

/** Whether `value` is a shortcut this app writes (for settings from a file). */
export function isShortcut(value: unknown): value is string {
  return (
    typeof value === 'string' &&
    /^((Mod|Ctrl|Meta|Alt|Shift)\+)*([^+]|\+|[A-Z][A-Za-z0-9]+)$/.test(value)
  );
}

/** The shortcuts in effect: the defaults with the user's changes. */
export function effectiveShortcuts(
  changes: Readonly<Partial<Record<CommandId, string | null>>>,
): Record<CommandId, string | null> {
  return { ...DEFAULT_SHORTCUTS, ...changes };
}

/** The command bound to `shortcut`, if any. */
export function commandFor(
  shortcuts: Readonly<Record<CommandId, string | null>>,
  shortcut: string,
): CommandId | undefined {
  return COMMANDS.find((id) => shortcuts[id] === shortcut);
}

/**
 * How well `text` matches `query`: the query's letters in order (not
 * necessarily together), case-insensitive; `null` if they are not all
 * there. Lower is better: matches at the start and close together win.
 */
export function matchScore(text: string, query: string): number | null {
  const haystack = text.toLowerCase();
  const needle = query.toLowerCase().replace(/\s+/g, '');
  let score = 0;
  let at = -1;
  for (const char of needle) {
    const next = haystack.indexOf(char, at + 1);
    if (next < 0) {
      return null;
    }
    // Gaps cost; the first letter far from the start costs too.
    score += at < 0 ? next : next - at - 1;
    at = next;
  }
  return score;
}

/** Whether a user agent string is macOS (shortcuts use ⌘ there). */
export function isMacPlatform(userAgent: string): boolean {
  return userAgent.includes('Mac');
}
