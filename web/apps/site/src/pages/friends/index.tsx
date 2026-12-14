import { useTranslation } from '@anime-hub/i18n';
import { Button, PageHeader } from '@anime-hub/ui';
import { Link, Navigate, useParams } from 'react-router';
import { FriendDiary, FriendsScreen, useFriend } from '../../features/friends';
import { FriendProfile } from '../../features/profile';

export function FriendsPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <PageHeader title={t('nav.friends')} caption={t('friends.caption')} />
      <p><Button asChild><Link to="/profile">{t('profile.mine')}</Link></Button></p>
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
      <FriendProfile linkId={linkId} />
      <FriendDiary linkId={linkId} />
    </main>
  );
}
