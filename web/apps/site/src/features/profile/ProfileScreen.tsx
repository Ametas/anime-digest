import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { type ProfileBlock, useFriendProfile, useMyProfile, useProfileSettings } from './hooks';
import { BLOCKS, ProfileSettingsSheet } from './ProfileSettingsSheet';
import { ProfileView, type ProfileSlots } from './ProfileView';

/** Мой профиль (`/profile`). */
export function ProfileScreen({ slots }: { slots?: ProfileSlots }) {
  const { t } = useTranslation('site');
  const q = useMyProfile();
  const settings = useProfileSettings();
  const [open, setOpen] = useState(false);
  if (q.isPending) return <SkeletonRows rows={4} aria-label={t('profile.loading')} />;
  if (q.isError) return <EmptyState title={t('profile.error')} />;
  // блоки, которые друзья не увидят: на своей странице они остаются, но с пометкой
  const hidden = new Set<ProfileBlock>(settings.data ? BLOCKS.filter((b) => !settings.data[`show_${b}`]) : []);
  return (
    <>
      <ProfileView profile={q.data} hidden={hidden} slots={slots} actions={<Button onClick={() => setOpen(true)}>{t('profile.settings.open')}</Button>} />
      <ProfileSettingsSheet open={open} onOpenChange={setOpen} />
    </>
  );
}

/** Профиль друга над его дневником. Пропавшую или закрытую связь объясняет сам дневник, здесь при ошибке — ничего. */
export function FriendProfile({ linkId, slots }: { linkId: number; slots?: ProfileSlots }) {
  const { t } = useTranslation('site');
  const q = useFriendProfile(linkId);
  if (q.isPending) return <SkeletonRows rows={3} aria-label={t('profile.loading')} />;
  if (q.isError) return null;
  return <ProfileView profile={q.data} slots={slots} />;
}
