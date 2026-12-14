import { AccessRow } from '../../features/access';
import { LookSettings } from '../../features/look';
import { NotificationsPanel, ProfilePanel, SubscriptionsList } from '../../features/notifications';
import { AccountRow, DiarySettingsPanel, PlanRow } from '../../features/settings';

/** Настройки строками: внешний вид, тариф, дневник, уведомления, доступ, аккаунт с выходом. Показываются в шторке (`app/SettingsHost`), отдельного экрана нет. */
export function SettingsPanels() {
  return (
    <>
      <LookSettings />
      <PlanRow />
      <DiarySettingsPanel />
      <ProfilePanel />
      <NotificationsPanel />
      <SubscriptionsList />
      <AccessRow />
      <AccountRow />
    </>
  );
}
