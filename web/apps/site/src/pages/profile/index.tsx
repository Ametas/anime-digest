import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { ProfileScreen } from '../../features/profile';

export function ProfilePage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.profile')} caption={t('profile.caption')} />
      <ProfileScreen />
    </main>
  );
}
