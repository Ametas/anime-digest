import { useTranslation } from '@anime-hub/i18n';
import { SettingRow } from '@anime-hub/ui';
import { LogoutButton, useProfile } from '../session';

/** Строка «Аккаунт»: кто вошёл и выход. */
export function AccountRow() {
  const { t } = useTranslation('site');
  const profile = useProfile();
  return (
    <SettingRow title={t('settings.account')} hint={t('settings.signedIn', { name: profile.data?.display_name ?? '' })}>
      <LogoutButton />
    </SettingRow>
  );
}
