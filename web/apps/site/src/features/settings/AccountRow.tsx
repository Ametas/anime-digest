import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingRow } from '@anime-hub/ui';
import { ConfirmWait, LogoutButton, useLogoutAll, useProfile } from '../session';

/** Строка «Аккаунт»: кто вошёл, выход на этом устройстве и на всех сразу (второе — с подтверждением в боте хаба). */
export function AccountRow() {
  const { t } = useTranslation('site');
  const profile = useProfile();
  const all = useLogoutAll();
  return (
    <SettingRow
      title={t('settings.account')}
      hint={
        <>
          {t('settings.signedIn', { name: profile.data?.display_name ?? '' })}
          {all.waiting && <ConfirmWait pending={all.waiting} />}
          {all.failure && <span role="alert"> {t(`session.logoutAll.error.${all.failure}`)}</span>}
        </>
      }
    >
      <LogoutButton />
      <Button variant="danger" size="sm" loading={all.busy} onClick={all.start}>
        {t('session.logoutAll.button')}
      </Button>
    </SettingRow>
  );
}
