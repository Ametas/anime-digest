import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { Link } from 'react-router';
import { setNotice, useNotice } from './notice';
import { PRIVACY_PAGE } from './paths';
import { useChoose } from './useChoice';
import styles from './VisitNotice.module.css';

/** Короткое уведомление об учёте посещений: показывается, пока человек не ответит. Обе кнопки одинаковые, отказ не спрятан. */
export function VisitNotice() {
  const { t } = useTranslation('site');
  const seen = useNotice();
  const choose = useChoose();
  if (seen) return null;
  return (
    <section className={styles.notice} data-glass aria-label={t('visits.notice.label')}>
      <p>
        {t('visits.notice.text')} <Link to={PRIVACY_PAGE}>{t('visits.notice.more')}</Link>
        {choose.isError && <span role="alert"> {t('visits.error')}</span>}
      </p>
      <div className={styles.actions}>
        <Button size="sm" loading={choose.isPending} onClick={() => choose.mutate(false)}>{t('visits.notice.refuse')}</Button>
        <Button size="sm" onClick={() => setNotice('seen')}>{t('visits.notice.accept')}</Button>
      </div>
    </section>
  );
}
