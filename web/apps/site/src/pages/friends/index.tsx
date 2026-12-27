import { Navigate, useParams } from 'react-router';
import { FriendDiary, FriendsScreen } from '../../features/friends';
import { FriendProfile } from '../../features/profile';
import { profileSlots } from '../profile/slots';

export function FriendsPage() {
  return <main><FriendsScreen /></main>;
}

/** Профиль и дневник одного друга: баннер сверху, раздел (аниме или манга) переключается в строке вкладок профиля и общий с дневником. Адрес `/friends/<link_id>`; нечисловой идентификатор уводит к списку. */
export function FriendPage() {
  const linkId = Number(useParams().linkId);
  const valid = Number.isInteger(linkId) && linkId > 0;
  if (!valid) return <Navigate to="/friends" replace />;
  return (
    <main>
      <FriendProfile linkId={linkId} slots={profileSlots} />
      <FriendDiary linkId={linkId} />
    </main>
  );
}
