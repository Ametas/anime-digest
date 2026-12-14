import { useTranslation } from '@anime-hub/i18n';
import { EmptyState, SkeletonRows } from '@anime-hub/ui';
import { useFriendProfile, useMyProfile } from './hooks';
import { ProfileView } from './ProfileView';

/** Мой профиль (`/profile`). */
export function ProfileScreen() {
  const { t } = useTranslation('site');
  const q = useMyProfile();
  if (q.isPending) return <SkeletonRows rows={4} aria-label={t('profile.loading')} />;
  if (q.isError) return <EmptyState title={t('profile.error')} />;
  return <ProfileView profile={q.data} />;
}

/** Профиль друга над его дневником. Пропавшую или закрытую связь объясняет сам дневник, здесь при ошибке — ничего. */
export function FriendProfile({ linkId }: { linkId: number }) {
  const { t } = useTranslation('site');
  const q = useFriendProfile(linkId);
  if (q.isPending) return <SkeletonRows rows={3} aria-label={t('profile.loading')} />;
  if (q.isError) return null;
  return <ProfileView profile={q.data} />;
}
