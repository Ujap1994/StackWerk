import { useRef, type KeyboardEvent, type PointerEvent, type ReactElement } from 'react';

/** Pixels one arrow key press moves a splitter. */
export const SPLITTER_STEP = 16;

/**
 * A vertical splitter between two panels: drag it, or focus it and use the
 * arrow keys (Home and End jump to the limits); a double click goes back to
 * the default width. `grow` is +1 when moving it to the right widens the
 * panel (a panel on the left), -1 for a panel on the right.
 */
export function Splitter({
  label,
  value,
  min,
  max,
  grow,
  testId,
  onChange,
  onCommit,
  onReset,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  grow: 1 | -1;
  testId: string;
  /** While dragging: the new width. */
  onChange: (value: number) => void;
  /** At the end of a change: the width to keep. */
  onCommit: (value: number) => void;
  onReset: () => void;
}): ReactElement {
  const dragRef = useRef<{ x: number; value: number; last: number } | null>(null);
  const clamp = (width: number): number => Math.round(Math.min(max, Math.max(min, width)));

  const onPointerDown = (event: PointerEvent<HTMLDivElement>): void => {
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragRef.current = { x: event.clientX, value, last: value };
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>): void => {
    const drag = dragRef.current;
    if (drag === null) {
      return;
    }
    drag.last = clamp(drag.value + grow * (event.clientX - drag.x));
    onChange(drag.last);
  };
  const onPointerUp = (): void => {
    const drag = dragRef.current;
    if (drag === null) {
      return;
    }
    dragRef.current = null;
    onCommit(drag.last);
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    const keys: Record<string, number> = {
      ArrowLeft: clamp(value - grow * SPLITTER_STEP),
      ArrowRight: clamp(value + grow * SPLITTER_STEP),
      Home: min,
      End: max,
    };
    const next = keys[event.key];
    if (next !== undefined) {
      event.preventDefault();
      onChange(next);
      onCommit(next);
    }
  };

  return (
    <div
      className="splitter"
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      tabIndex={0}
      data-testid={testId}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerUp}
      onKeyDown={onKeyDown}
      onDoubleClick={onReset}
    />
  );
}
