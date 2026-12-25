import { useTranslation } from '@anime-hub/i18n';
import { EmptyState, Section, SkeletonList } from '@anime-hub/ui';
import { BlockedList } from './BlockedList';
import { FriendRow } from './FriendRow';
import { useFriends } from './hooks';
import { IncomingShares } from './IncomingShares';
import { InviteBlock } from './InviteBlock';
import { MyVisibility } from './MyVisibility';
import styles from './Friends.module.css';

/** Экран «Друзья»: что они советуют, мои друзья (имя открывает дневник друга), приглашение и приём кода, как меня видят, заблокированные. Права и лимиты решает API. */
export function FriendsScreen() {
  const { t } = useTranslation('site');
  const friends = useFriends();
  const used = friends.data?.used ?? 0;
  const limit = friends.data?.limit;
  return (
    <div className={styles.page}>
      <IncomingShares />
      <Section title={t('friends.list.title')} aside={friends.data ? (limit == null ? t('friends.list.count', { count: used }) : t('friends.list.countOf', { used, limit })) : undefined}>
        {friends.isPending && <SkeletonList rows={5} thumb="round" trailing aria-label={t('friends.loading')} />}
        {friends.isError && <p role="alert">{t('friends.error')}</p>}
        {friends.data && friends.data.items.length === 0 && <EmptyState title={t('friends.list.emptyTitle')}><p>{t('friends.list.emptyHint')}</p></EmptyState>}
        {friends.data && friends.data.items.length > 0 && (
          <ul className={styles.friends}>
            {friends.data.items.map((f) => <FriendRow key={f.link_id} friend={f} />)}
          </ul>
        )}
      </Section>
      <InviteBlock />
      <MyVisibility />
      <BlockedList />
    </div>
  );
}
