import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Avatar, OverlayButton, Panel, Skeleton } from '@anime-hub/ui';
import { Link } from 'react-router';
import { TitleCover, TitleProgress } from '../diary';
import { FriendMenu } from './FriendMenu';
import { useActiveLabel } from './model';
import styles from './FriendsBoard.module.css';

type Friend = components['schemas']['FriendItem'];
type Now = components['schemas']['FriendNow'];

/** Нижняя часть карточки: обложки «смотрит сейчас» с прогрессом, а без них — почему пусто. */
function Watching({ friend, now, pending }: { friend: Friend; now?: Now; pending: boolean }) {
  const { t } = useTranslation('site');
  if (friend.they_show === 'none') return <p className={styles.quiet}>{t('friends.card.closed')}</p>;
  if (pending) return <div className={styles.covers} aria-hidden="true">{[0, 1, 2, 3].map((i) => <Skeleton key={i} shape="cover" />)}</div>;
  if (!now || now.watching.length === 0) return <p className={styles.quiet}>{t('friends.card.nothing')}</p>;
  return (
    <ul className={styles.covers} aria-label={t('friends.card.watching', { name: friend.name })}>
      {now.watching.map(({ title, progress }) => (
        <li key={title.id}>
          <TitleCover title={title} bare compact />
          <span className={styles.coverName} title={title.name}>{title.name}</span>
          <TitleProgress title={title} progress={progress} />
        </li>
      ))}
    </ul>
  );
}

/** Карточка друга: кто это, когда был активен и что смотрит. Нажатие в любом месте открывает его дневник, «⋯» — настройки этого друга. */
export function FriendCard({ friend, now, pending }: { friend: Friend; now?: Now; pending: boolean }) {
  const { t, i18n } = useTranslation('site');
  const active = useActiveLabel();
  const since = new Intl.DateTimeFormat(i18n.language, { month: 'long', year: 'numeric' }).format(new Date(friend.since));
  return (
    <li>
      <Panel interactive className={styles.card}>
        <OverlayButton asChild aria-label={friend.name}><Link to={`/friends/${friend.link_id}`} /></OverlayButton>
        <div className={styles.head}>
          <Avatar name={friend.name} seed={friend.link_id} />
          <div className={styles.who}>
            <b className={styles.name}>{friend.name}</b>
            <span className={styles.meta}>{now?.last_active ? active(now.last_active) : t('friends.card.since', { date: since })}</span>
          </div>
          <FriendMenu friend={friend} />
        </div>
        <Watching friend={friend} now={now} pending={pending} />
      </Panel>
    </li>
  );
}
