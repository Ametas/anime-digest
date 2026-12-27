import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, SettingsIcon } from '@anime-hub/ui';
import { useState } from 'react';
import { useMedia } from '../media';
import { type ProfileBlock, useFriendProfile, useMyProfile, useProfileSettings } from './hooks';
import { BLOCKS, ProfileSettingsSheet } from './ProfileSettingsSheet';
import { previewProfile } from './model';
import { ProfileSkeleton } from './ProfileSkeleton';
import { ProfileView, type ProfileSlots } from './ProfileView';

/** Мой профиль (`/profile`): блоки дневника — выбранного раздела, достижения общие. */
export function ProfileScreen({ slots }: { slots?: ProfileSlots }) {
  const { t } = useTranslation('site');
  const { media } = useMedia();
  const [preview, setPreview] = useState(false);
  const q = useMyProfile(media);
  const settings = useProfileSettings();
  const [open, setOpen] = useState(false);
  if (q.isPending) return <ProfileSkeleton />;
  if (q.isError) return <EmptyState title={t('profile.error')} />;
  // блоки, которые друзья не увидят: на своей странице они остаются, но с пометкой
  const hidden = new Set<ProfileBlock>(settings.data ? BLOCKS.filter((b) => !settings.data[`show_${b}`]) : []);
  const { profile, media: shown } = q.data;
  return (
    <>
      <ProfileView profile={preview ? previewProfile(profile, hidden) : profile} media={shown} busy={q.isPlaceholderData} hidden={hidden} slots={slots} preview={preview} actions={
        preview ? <Button variant="onFill" size="sm" onClick={() => setPreview(false)}>{t('profile.back')}</Button> :
          <Button variant="onFill" size="icon" aria-label={t('profile.settings.open')} title={t('profile.settings.open')} onClick={() => setOpen(true)}><SettingsIcon /></Button>
      } />
      <ProfileSettingsSheet open={open} onOpenChange={setOpen} onPreview={() => { setOpen(false); setPreview(true); }} />
    </>
  );
}

/** Профиль друга над его дневником. Пропавшую или закрытую связь объясняет сам дневник, здесь при ошибке — ничего. */
export function FriendProfile({ linkId, slots }: { linkId: number; slots?: ProfileSlots }) {
  const { media } = useMedia();
  const q = useFriendProfile(linkId, media);
  if (q.isPending) return <ProfileSkeleton />;
  if (q.isError) return null;
  return <ProfileView profile={q.data.profile} media={q.data.media} busy={q.isPlaceholderData} slots={slots} />;
}
