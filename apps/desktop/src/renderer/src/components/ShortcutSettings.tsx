import { useState, type KeyboardEvent, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import {
  COMMANDS,
  commandFor,
  DEFAULT_SHORTCUTS,
  effectiveShortcuts,
  formatShortcut,
  isMacPlatform,
  RESERVED_SHORTCUTS,
  shortcutOf,
  type CommandId,
} from '@shared/commands';

type Changes = Readonly<Partial<Record<CommandId, string | null>>>;

/**
 * The keyboard shortcuts of the workspace's commands: click one and press
 * the new keys (Backspace removes it, Escape keeps it). A shortcut another
 * command had moves here; the menu's and the system's shortcuts stay theirs.
 */
export function ShortcutSettings({
  changes,
  onChange,
}: {
  changes: Changes;
  onChange: (changes: Changes) => void;
}): ReactElement {
  const { t } = useTranslation();
  const isMac = isMacPlatform(navigator.userAgent);
  const shortcuts = effectiveShortcuts(changes);
  const [recording, setRecording] = useState<CommandId | null>(null);
  const [message, setMessage] = useState('');

  const record = (id: CommandId, event: KeyboardEvent<HTMLButtonElement>): void => {
    if (recording !== id) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    if (event.key === 'Escape') {
      setRecording(null);
      return;
    }
    const removing = event.key === 'Backspace';
    const shortcut = removing ? null : shortcutOf(event, isMac);
    if (!removing && shortcut === null) {
      // A modifier on its own: wait for the key.
      return;
    }
    const next: Partial<Record<CommandId, string | null>> = { ...changes, [id]: shortcut };
    let note = '';
    if (shortcut !== null) {
      const shown = formatShortcut(shortcut, isMac);
      if (RESERVED_SHORTCUTS.includes(shortcut)) {
        setMessage(t('settings.shortcutReserved', { shortcut: shown }));
        return;
      }
      const other = commandFor(shortcuts, shortcut);
      if (other !== undefined && other !== id) {
        next[other] = null;
        note = t('settings.shortcutMoved', { shortcut: shown, command: t(`commands.${other}`) });
      }
    }
    setMessage(note);
    setRecording(null);
    onChange(next);
  };

  return (
    <fieldset className="field">
      <legend className="field__label">{t('settings.shortcuts')}</legend>
      <ul className="shortcuts">
        {COMMANDS.map((id) => {
          const shortcut = shortcuts[id];
          return (
            <li key={id} className="shortcuts__row">
              <span>{t(`commands.${id}`)}</span>
              <button
                type="button"
                className={`shortcuts__key${recording === id ? ' shortcuts__key--recording' : ''}`}
                data-testid={`shortcut-${id}`}
                aria-label={t('settings.shortcutChange', { command: t(`commands.${id}`) })}
                onClick={() => {
                  setRecording(id);
                  setMessage('');
                }}
                onBlur={() => {
                  setRecording(null);
                }}
                onKeyDown={(event) => {
                  record(id, event);
                }}
              >
                {recording === id
                  ? t('settings.shortcutPress')
                  : shortcut === null
                    ? t('settings.shortcutNone')
                    : formatShortcut(shortcut, isMac)}
              </button>
            </li>
          );
        })}
      </ul>
      <p className="field__hint" role="status" data-testid="shortcut-message">
        {message === '' ? t('settings.shortcutsHint') : message}
      </p>
      <div className="button-row">
        <button
          type="button"
          className="button"
          data-testid="shortcuts-reset"
          disabled={COMMANDS.every((id) => shortcuts[id] === DEFAULT_SHORTCUTS[id])}
          onClick={() => {
            setMessage('');
            onChange({});
          }}
        >
          {t('settings.shortcutsReset')}
        </button>
      </div>
    </fieldset>
  );
}
