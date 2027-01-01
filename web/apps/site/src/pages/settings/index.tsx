import { SpeechSettings } from '../../features/speech';
import { AccessRow } from '../../features/access';
import { ImportRow } from '../../features/import';
import { LoginsPanel } from '../../features/login';
import { LookSettings } from '../../features/look';
import { NotificationsPanel, ProfilePanel, SubscriptionsList } from '../../features/notifications';
import { ShortcutRow } from '../../features/telegram';
import { PrivacyRow } from '../../features/visits';
import { AccountRow, DiarySettingsPanel, PlanRow } from '../../features/settings';

/** Настройки строками: внешний вид, тариф, дневник, уведомления, конфиденциальность, доступ, аккаунт с выходом. Показываются в шторке (`app/SettingsHost`), отдельного экрана нет. */
export function SettingsPanels() {
  return (
    <>
      <LookSettings />
      <ShortcutRow />
      <PlanRow />
      <DiarySettingsPanel />
      <ImportRow />
      <ProfilePanel />
      <NotificationsPanel />
      <SubscriptionsList />
      <PrivacyRow />
      <SpeechSettings />
      <AccessRow />
      <LoginsPanel />
      <AccountRow />
    </>
  );
}
