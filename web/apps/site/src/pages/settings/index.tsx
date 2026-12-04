import { useTranslation } from '@anime-hub/i18n';
import { PageHeader, Panel } from '@anime-hub/ui';
import { DiarySettingsPanel } from '../../features/settings';
import { LogoutButton, useProfile } from '../../features/session';
import styles from './SettingsPage.module.css';

/** Настройки: дневник (из API) и аккаунт с выходом. */
export function SettingsPage() {
  const { t } = useTranslation('site');
  const profile = useProfile();
  return (
    <main>
      <PageHeader title={t('nav.settings')} />
      <div className={styles.page}>
        <DiarySettingsPanel />
        <Panel title={t('settings.account')}>
          <p>{t('settings.signedIn', { name: profile.data?.display_name ?? '' })}</p>
          <LogoutButton />
        </Panel>
      </div>
    </main>
  );
}
