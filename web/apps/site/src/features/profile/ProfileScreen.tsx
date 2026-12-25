import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState } from '@anime-hub/ui';
import { useState } from 'react';
import { MediaSwitch, useMedia } from '../media';
import { type ProfileBlock, useFriendProfile, useMyProfile, useProfileSettings } from './hooks';
import { BLOCKS, ProfileSettingsSheet } from './ProfileSettingsSheet';
import { ProfileSkeleton } from './ProfileSkeleton';
import { ProfileView, type ProfileSlots } from './ProfileView';

/** Мой профиль (`/profile`): блоки дневника — выбранного раздела, достижения общие. */
export function ProfileScreen({ slots }: { slots?: ProfileSlots }) {
  const { t } = useTranslation('site');
  const { media } = useMedia();
  const q = useMyProfile(media);
  const settings = useProfileSettings();
  const [open, setOpen] = useState(false);
  if (q.isPending) return <ProfileSkeleton />;
  if (q.isError) return <EmptyState title={t('profile.error')} />;
  // блоки, которые друзья не увидят: на своей странице они остаются, но с пометкой
  const hidden = new Set<ProfileBlock>(settings.data ? BLOCKS.filter((b) => !settings.data[`show_${b}`]) : []);
  return (
    <>
      <MediaSwitch />
      <ProfileView profile={q.data} media={media} hidden={hidden} slots={slots} actions={<Button onClick={() => setOpen(true)}>{t('profile.settings.open')}</Button>} />
      <ProfileSettingsSheet open={open} onOpenChange={setOpen} />
    </>
  );
}

/** Профиль друга над его дневником. Пропавшую или закрытую связь объясняет сам дневник, здесь при ошибке — ничего. */
export function FriendProfile({ linkId, slots }: { linkId: number; slots?: ProfileSlots }) {
  const { media } = useMedia();
  const q = useFriendProfile(linkId, media);
  if (q.isPending) return <ProfileSkeleton compact />;
  if (q.isError) return null;
  return <ProfileView profile={q.data} media={media} slots={slots} />;
}
