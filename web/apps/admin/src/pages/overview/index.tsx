import { useTranslation } from '@anime-hub/i18n';
import { Placeholder } from '@anime-hub/ui';

/** Обзор: цифры по пользователям, оплатам и росту у API ещё нет, поэтому три заглушки. */
export function OverviewPage() {
  const { t } = useTranslation('admin');
  return (
    <>
      <Placeholder title={t('overview.users.title')} label={t('common.soon')}>{t('overview.users.hint')}</Placeholder>
      <Placeholder title={t('overview.revenue.title')} label={t('common.soon')}>{t('overview.revenue.hint')}</Placeholder>
      <Placeholder title={t('overview.health.title')} label={t('common.soon')}>{t('overview.health.hint')}</Placeholder>
    </>
  );
}
