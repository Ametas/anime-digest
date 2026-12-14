import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { ProfileScreen } from '../../features/profile';

export function ProfilePage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.profile')} caption={t('profile.caption')} />
      {/* Достижения подключает их фича: `<ProfileScreen slots={{ achievements: <AchievementsPanel />, pinned: <PinnedAchievements /> }} />` (docs/profile-design.md, «Места под достижения») */}
      <ProfileScreen />
    </main>
  );
}
