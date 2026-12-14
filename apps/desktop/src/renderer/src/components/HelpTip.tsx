import { createContext, use, useId, useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

/** Opens a page of the documentation, for example `guide/stacking#loupe`. */
export const HelpContext = createContext<(page: string) => void>(() => undefined);

/**
 * Inline help: a small “?” next to a heading that shows a short explanation
 * below it, with a link to the documentation for more.
 */
export function HelpTip({ text, page }: { text: string; page: string }): ReactElement {
  const { t } = useTranslation();
  const openHelp = use(HelpContext);
  const [open, setOpen] = useState(false);
  const id = useId();
  return (
    <>
      <button
        type="button"
        className="help-tip"
        aria-expanded={open}
        aria-controls={id}
        aria-label={t('help.show')}
        data-testid="help-tip"
        onClick={() => {
          setOpen(!open);
        }}
      >
        ?
      </button>
      {open ? (
        <span className="help-tip__text" id={id} role="note">
          {text}{' '}
          <button
            type="button"
            className="link-button"
            onClick={() => {
              openHelp(page);
            }}
          >
            {t('help.more')}
          </button>
        </span>
      ) : null}
    </>
  );
}
