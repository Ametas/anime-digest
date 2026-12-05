import { useTranslation } from '@anime-hub/i18n';
import { Placeholder } from '@anime-hub/ui';

/** Оплаты: сводного списка и возвратов в API нет; платежи конкретного пользователя — в его карточке. */
export function PaymentsPage() {
  const { t } = useTranslation('admin');
  return (
    <>
      <Placeholder title={t('payments.list.title')} label={t('common.soon')}>{t('payments.list.hint')}</Placeholder>
      <Placeholder title={t('payments.refund.title')} label={t('common.soon')}>{t('payments.refund.hint')}</Placeholder>
    </>
  );
}
