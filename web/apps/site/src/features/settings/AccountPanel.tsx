import { useTranslation } from '@anime-hub/i18n';
import { SettingGroup, SettingRow } from '@anime-hub/ui';
import { useLogout, useLogoutAll, useProfile } from '../session';

/** Выход: на этом устройстве (здесь же видно, кто вошёл) и на всех сразу. */
export function AccountPanel() {
  const { t } = useTranslation('site');
  const profile = useProfile();
  const here = useLogout();
  const all = useLogoutAll();
  return (
    <SettingGroup error={all.failed && t('session.logoutAll.error')}>
      <SettingRow title={t('session.logout')} hint={t('settings.signedIn', { name: profile.data?.display_name ?? '' })} busy={here.busy} onRun={here.start} />
      <SettingRow title={t('session.logoutAll.button')} tone="danger" busy={all.busy} onRun={all.start} />
    </SettingGroup>
  );
}
