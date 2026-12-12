import type { ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import { Modal } from './Modal';

/**
 * The pre-release notice. On first start it must be acknowledged; from the
 * Help menu it can simply be closed.
 */
export function DisclaimerNotice({
  open,
  firstStart,
  onAccept,
}: {
  open: boolean;
  firstStart: boolean;
  onAccept: () => void;
}): ReactElement {
  const { t } = useTranslation();
  return (
    <Modal
      open={open}
      title={t('disclaimer.title')}
      dismissable={!firstStart}
      onClose={onAccept}
      testId="disclaimer"
      className="modal--narrow"
    >
      <p className="disclaimer-text">{t('disclaimer.body')}</p>
      <div className="modal__actions">
        <button
          type="button"
          className="button button--primary"
          data-testid="disclaimer-accept"
          autoFocus
          onClick={onAccept}
        >
          {t('disclaimer.accept')}
        </button>
      </div>
    </Modal>
  );
}
