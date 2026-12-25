import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { Navigate, useParams } from 'react-router';
import { FriendDiary, FriendsScreen, useFriend } from '../../features/friends';
import { MediaSwitch } from '../../features/media';
import { FriendProfile } from '../../features/profile';
import { profileSlots } from '../profile/slots';

export function FriendsPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.friends')} caption={t('friends.caption')} />
      <FriendsScreen />
    </main>
  );
}

/** Дневник одного друга: адрес `/friends/<link_id>`; нечисловой идентификатор уводит к списку. */
export function FriendPage() {
  const { t } = useTranslation('site');
  const linkId = Number(useParams().linkId);
  const valid = Number.isInteger(linkId) && linkId > 0;
  const friend = useFriend(valid ? linkId : 0);
  if (!valid) return <Navigate to="/friends" replace />;
  return (
    <main>
      <PageHeader title={friend.data?.name ?? t('nav.friends')} caption={t('friends.diary.caption')} />
      <MediaSwitch />
      <FriendProfile linkId={linkId} slots={profileSlots} />
      <FriendDiary linkId={linkId} />
    </main>
  );
}
