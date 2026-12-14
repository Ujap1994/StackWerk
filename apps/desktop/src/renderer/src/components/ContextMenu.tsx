import {
  Fragment,
  useEffect,
  useRef,
  type KeyboardEvent,
  type MouseEvent,
  type ReactElement,
} from 'react';

/** One command of a context menu. */
export interface MenuItem {
  readonly label: string;
  /** The shortcut as people read it. */
  readonly shortcut: string | null;
  readonly enabled: boolean;
  readonly run: () => void;
  /** A line above it starts a new group. */
  readonly separated?: true;
}

/** Where a context menu opens and what it offers. */
export interface MenuRequest {
  readonly x: number;
  readonly y: number;
  readonly items: readonly MenuItem[];
}

/** Room a menu needs at the window's edges (CSS pixels). */
const MENU_WIDTH = 260;
const ITEM_HEIGHT = 32;

/**
 * Where a context menu opens for an event: at the pointer, or for the
 * keyboard (the menu key, Shift+F10) below the focused element.
 */
export function menuPosition(event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>): {
  x: number;
  y: number;
} {
  if ('clientX' in event && (event.clientX !== 0 || event.clientY !== 0)) {
    return { x: event.clientX, y: event.clientY };
  }
  const box = event.currentTarget.getBoundingClientRect();
  return { x: box.left + 8, y: box.bottom };
}

/** Whether a key press asks for the context menu. */
export function isMenuKey(event: KeyboardEvent<HTMLElement>): boolean {
  return event.key === 'ContextMenu' || (event.key === 'F10' && event.shiftKey);
}

/**
 * A context menu: the first command has the focus, the arrow keys move it,
 * Enter runs a command, Escape, Tab or a click elsewhere close the menu.
 */
export function ContextMenu({
  request,
  onClose,
}: {
  request: MenuRequest | null;
  onClose: () => void;
}): ReactElement | null {
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    menuRef.current?.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
  }, [request]);

  if (request === null) {
    return null;
  }
  const rows = request.items.length;
  const left = Math.max(0, Math.min(request.x, window.innerWidth - MENU_WIDTH));
  const top = Math.max(0, Math.min(request.y, window.innerHeight - rows * ITEM_HEIGHT - 16));

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault();
      onClose();
      return;
    }
    const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
    if (step === 0) {
      return;
    }
    event.preventDefault();
    const buttons = Array.from(
      event.currentTarget.querySelectorAll<HTMLButtonElement>('button:not(:disabled)'),
    );
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    buttons[(at + step + buttons.length) % buttons.length]?.focus();
  };

  return (
    <div
      className="context-menu__backdrop"
      data-testid="context-backdrop"
      onPointerDown={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
      onContextMenu={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <div
        ref={menuRef}
        className="context-menu"
        role="menu"
        data-testid="context-menu"
        style={{ left, top }}
        onKeyDown={onKeyDown}
      >
        {request.items.map((item) => (
          <Fragment key={item.label}>
            {item.separated === true ? <hr className="context-menu__separator" /> : null}
            <button
              type="button"
              role="menuitem"
              className="context-menu__item"
              disabled={!item.enabled}
              onClick={() => {
                onClose();
                item.run();
              }}
            >
              <span>{item.label}</span>
              {item.shortcut === null ? null : (
                <kbd className="context-menu__key">{item.shortcut}</kbd>
              )}
            </button>
          </Fragment>
        ))}
      </div>
    </div>
  );
}
