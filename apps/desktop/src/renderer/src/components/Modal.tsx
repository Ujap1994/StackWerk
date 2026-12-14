import { useEffect, useId, useRef, type ReactElement, type ReactNode } from 'react';

export interface ModalProps {
  readonly open: boolean;
  readonly title: string;
  /** `false` for notices that must be acknowledged (no Escape, no backdrop click). */
  readonly dismissable?: boolean;
  /** Called when the user dismisses the dialog (not needed when it cannot be). */
  readonly onClose?: () => void;
  readonly testId: string;
  readonly className?: string;
  readonly children: ReactNode;
}

/**
 * A modal dialog on the native `<dialog>` element: focus stays inside, the
 * page behind is inert, Escape and a click on the backdrop close it.
 */
export function Modal({
  open,
  title,
  dismissable = true,
  onClose,
  testId,
  className,
  children,
}: ModalProps): ReactElement {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();

  useEffect(() => {
    // eslint-disable-next-line @typescript-eslint/no-non-null-assertion -- React sets the ref before effects run.
    const dialog = ref.current!;
    if (open) {
      dialog.showModal();
    } else {
      dialog.close();
    }
  }, [open]);

  return (
    <dialog
      ref={ref}
      className={className === undefined ? 'modal' : `modal ${className}`}
      aria-labelledby={titleId}
      data-testid={testId}
      onCancel={(event) => {
        event.preventDefault();
        if (dismissable) {
          onClose?.();
        }
      }}
      onClick={(event) => {
        if (dismissable && event.target === event.currentTarget) {
          onClose?.();
        }
      }}
    >
      {open && (
        <div className="modal__body">
          <h2 id={titleId} className="modal__title">
            {title}
          </h2>
          {children}
        </div>
      )}
    </dialog>
  );
}
