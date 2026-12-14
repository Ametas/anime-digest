import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { ProfileScreen } from '../../features/profile';
import { profileSlots } from './slots';

export function ProfilePage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.profile')} caption={t('profile.caption')} />
      <ProfileScreen slots={profileSlots} />
    </main>
  );
}
