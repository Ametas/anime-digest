import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { AccessRow } from '../../features/access';
import { LookSettings } from '../../features/look';
import { NotificationsPanel, ProfilePanel, SubscriptionsList } from '../../features/notifications';
import { AccountRow, DiarySettingsPanel, PlanRow } from '../../features/settings';
import styles from './SettingsPage.module.css';

/** Настройки строками, как в демо: дневник (из API), тариф и аккаунт с выходом. */
export function SettingsPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.settings')} />
      <div className={styles.page}>
        <LookSettings />
        <PlanRow />
        <DiarySettingsPanel />
        <ProfilePanel />
        <NotificationsPanel />
        <SubscriptionsList />
        <AccessRow />
        <AccountRow />
      </div>
    </main>
  );
}
