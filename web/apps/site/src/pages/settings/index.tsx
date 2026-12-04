import { useTranslation } from '@anime-hub/i18n';
import { Panel } from '@anime-hub/ui';
import { LogoutButton, useProfile } from '../../features/session';

/** Настройки: пока только аккаунт и выход; остальные разделы — в задаче W3 (Настройки). */
export function SettingsPage() {
  const { t } = useTranslation('site');
  const profile = useProfile();
  return (
    <>
      <h1>{t('nav.settings')}</h1>
      <Panel title={t('settings.account')}>
        <p>{t('settings.signedIn', { name: profile.data?.display_name ?? '' })}</p>
        <LogoutButton />
      </Panel>
    </>
  );
}
