import { useEffect, useState, type ReactElement } from 'react';

import {
  formatShortcut,
  isMacPlatform,
  isMenuCommand,
  MENU_SHORTCUTS,
  type CommandId,
  type MenuCommandId,
} from '@shared/commands';

/** How long the pointer rests on an element before its tooltip shows (ms). */
export const TOOLTIP_DELAY = 500;

interface Tip {
  readonly text: string;
  readonly shortcut: string | null;
  readonly x: number;
  readonly y: number;
}

/**
 * Tooltips for every element with `data-tip` (a short explanation) and,
 * optionally, `data-tip-command` (the command whose shortcut is shown).
 * They appear when the pointer rests on the element or the keyboard
 * focuses it, and go away when it leaves, on a click or with Escape.
 */
export function TooltipLayer({
  shortcuts,
}: {
  /** The shortcuts in effect. */
  shortcuts: Readonly<Record<CommandId, string | null>>;
}): ReactElement | null {
  const [tip, setTip] = useState<Tip | null>(null);

  useEffect(() => {
    const isMac = isMacPlatform(navigator.userAgent);
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tipFor = (target: EventTarget | null): HTMLElement | null =>
      target instanceof Element ? target.closest<HTMLElement>('[data-tip]') : null;
    const show = (element: HTMLElement): void => {
      const box = element.getBoundingClientRect();
      const command = element.dataset['tipCommand'] as CommandId | MenuCommandId | undefined;
      const shortcut =
        command === undefined
          ? null
          : isMenuCommand(command)
            ? MENU_SHORTCUTS[command]
            : shortcuts[command];
      setTip({
        text: String(element.dataset['tip']),
        shortcut: shortcut === null ? null : formatShortcut(shortcut, isMac),
        x: box.left + box.width / 2,
        y: box.bottom + 6,
      });
    };
    const hide = (): void => {
      clearTimeout(timer);
      setTip(null);
    };
    const onOver = (event: Event): void => {
      const element = tipFor(event.target);
      clearTimeout(timer);
      if (element === null) {
        setTip(null);
        return;
      }
      timer = setTimeout(() => {
        show(element);
      }, TOOLTIP_DELAY);
    };
    const onFocus = (event: Event): void => {
      const element = tipFor(event.target);
      if (element === null) {
        hide();
      } else {
        show(element);
      }
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === 'Escape') {
        hide();
      }
    };
    document.addEventListener('pointerover', onOver);
    document.addEventListener('focusin', onFocus);
    document.addEventListener('pointerdown', hide);
    document.addEventListener('focusout', hide);
    document.addEventListener('keydown', onKey);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('pointerover', onOver);
      document.removeEventListener('focusin', onFocus);
      document.removeEventListener('pointerdown', hide);
      document.removeEventListener('focusout', hide);
      document.removeEventListener('keydown', onKey);
    };
  }, [shortcuts]);

  if (tip === null) {
    return null;
  }
  return (
    <div
      className="tooltip"
      role="tooltip"
      data-testid="tooltip"
      style={{ left: Math.max(8, Math.min(tip.x, window.innerWidth - 8)), top: tip.y }}
    >
      {tip.text}
      {tip.shortcut === null ? null : <kbd className="tooltip__key">{tip.shortcut}</kbd>}
    </div>
  );
}
