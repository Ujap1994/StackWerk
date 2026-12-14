import { useState, type KeyboardEvent, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import { matchScore } from '@shared/commands';

import { Modal } from './Modal';

/** One command in the palette. */
export interface PaletteEntry {
  readonly id: string;
  readonly label: string;
  /** The shortcut as people read it, if there is one. */
  readonly shortcut: string | null;
  readonly enabled: boolean;
  readonly run: () => void;
}

/**
 * Finds and runs any command by typing a few of its letters: arrow keys
 * choose, Enter runs, Escape closes. Commands that cannot run now are
 * shown dimmed.
 */
export function CommandPalette({
  open,
  entries,
  onClose,
}: {
  open: boolean;
  entries: readonly PaletteEntry[];
  onClose: () => void;
}): ReactElement {
  const { t } = useTranslation();
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const found = entries
    .flatMap((entry, order) => {
      const score = matchScore(entry.label, query);
      return score === null ? [] : [{ entry, order, score }];
    })
    .sort((a, b) => a.score - b.score || a.order - b.order)
    .map((match) => match.entry);
  const current = Math.min(active, Math.max(0, found.length - 1));

  const run = (entry: PaletteEntry | undefined): void => {
    if (entry?.enabled === true) {
      onClose();
      entry.run();
    }
  };
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>): void => {
    const moves: Record<string, number> = { ArrowDown: 1, ArrowUp: -1 };
    const move = moves[event.key];
    if (move !== undefined) {
      event.preventDefault();
      setActive(Math.min(found.length - 1, Math.max(0, current + move)));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      run(found[current]);
    } else if (event.key === 'Escape') {
      // A search field would only clear its text.
      event.preventDefault();
      onClose();
    }
  };

  return (
    <Modal
      open={open}
      title={t('palette.title')}
      onClose={onClose}
      testId="palette"
      className="palette"
    >
      <input
        className="palette__search"
        data-testid="palette-search"
        type="text"
        role="combobox"
        aria-expanded
        aria-controls="palette-list"
        aria-activedescendant={found.length > 0 ? `palette-${String(current)}` : undefined}
        aria-label={t('palette.search')}
        placeholder={t('palette.search')}
        value={query}
        onChange={(event) => {
          setQuery(event.target.value);
          setActive(0);
        }}
        onKeyDown={onKeyDown}
      />
      <ul className="palette__list" id="palette-list" role="listbox">
        {found.map((entry, index) => (
          <li
            key={entry.id}
            id={`palette-${String(index)}`}
            role="option"
            aria-selected={index === current}
            aria-disabled={!entry.enabled}
            className={`palette__item${index === current ? ' palette__item--active' : ''}`}
            data-testid="palette-item"
            onPointerMove={() => {
              setActive(index);
            }}
            onClick={() => {
              run(entry);
            }}
          >
            <span>{entry.label}</span>
            {entry.shortcut === null ? null : <kbd className="palette__key">{entry.shortcut}</kbd>}
          </li>
        ))}
        {found.length === 0 ? <li className="palette__empty">{t('palette.none')}</li> : null}
      </ul>
    </Modal>
  );
}
