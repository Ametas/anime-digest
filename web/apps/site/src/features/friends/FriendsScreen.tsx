import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, EyeIcon, OverlayButton, PageHeader, Section, Segmented, SkeletonList } from '@anime-hub/ui';
import { useState } from 'react';
import { pendingInvite } from '../telegram';
import { FriendCard } from './FriendCard';
import { FriendsFeed } from './FriendsFeed';
import { useFriendSettings, useFriends, useFriendsNow } from './hooks';
import { IncomingShares } from './IncomingShares';
import { InviteSheet, type InviteTab } from './InviteSheet';
import { VisibilitySheet } from './VisibilitySheet';
import styles from './FriendsBoard.module.css';

/** Пока друзей мало, рядом с ними остаётся место «пригласить ещё»; дальше хватает кнопки в шапке. */
const FEW = 3;

type View = 'people' | 'news';

/** Призрачные карточки рядом с приглашением: какими друзья будут выглядеть. */
const GHOSTS = (
  <div className={styles.ghosts}>
    {[0, 1, 2].map((i) => <div key={i} className={styles.ghost}><i /><span><i /><i /></span><i /><i /></div>)}
  </div>
);

/** Друзья и лента. На широком экране рядом, на узком их переключают вкладки. */
function Board({ onInvite }: { onInvite: () => void }) {
  const { t } = useTranslation('site');
  const friends = useFriends().data!;
  const now = useFriendsNow();
  const [view, setView] = useState<View>('people');
  const { items, used, limit } = friends;
  const of = new Map(now.data?.items.map((n) => [n.link_id, n]));
  return (
    <div>
      <Segmented<View> block className={styles.switch} aria-label={t('friends.view')} value={view} onValueChange={setView}
        options={[{ value: 'people', label: t('nav.friends') }, { value: 'news', label: t('friends.feed.title') }]} />
      <div className={styles.columns} data-view={view}>
        <Section plain className={styles.people} title={t('friends.list.title')} aside={limit == null ? t('friends.list.count', { count: used }) : t('friends.list.countOf', { used, limit })}>
          <ul className={styles.cards}>
            {items.map((f) => <FriendCard key={f.link_id} friend={f} now={of.get(f.link_id)} pending={now.isPending} />)}
            {items.length < FEW && (
              <li><EmptyState className={styles.invite} title={t('friends.list.more')}><OverlayButton aria-label={t('friends.list.more')} onClick={onInvite} /></EmptyState></li>
            )}
          </ul>
        </Section>
        <Section plain className={styles.news} title={t('friends.feed.title')}><FriendsFeed /></Section>
      </div>
    </div>
  );
}

/**
 * Экран «Друзья»: что советуют, друзья с тем, что они смотрят, и лента «Что нового». Настройки открываются кнопками шапки: «Как меня видят» и «Новый друг».
 * Права и лимиты решает API. Приглашение из ссылки в миниапп сразу открывает шторку с ним.
 */
export function FriendsScreen() {
  const { t } = useTranslation('site');
  const friends = useFriends();
  const level = useFriendSettings().data?.default_level;
  const [me, setMe] = useState(false);
  const [tab, setTab] = useState<InviteTab>(() => (pendingInvite() ? 'code' : 'link'));
  const [inviting, setInviting] = useState(() => pendingInvite() !== null);
  const invite = (next: InviteTab) => { setTab(next); setInviting(true); };
  return (
    <>
      <PageHeader title={t('nav.friends')} caption={(
        <span className={styles.actions}>
          <Button onClick={() => setMe(true)}><EyeIcon />{level ? t('friends.me.open', { level: t(`friends.level.${level}`).toLowerCase() }) : t('friends.me.title')}</Button>
          <Button variant="fill" onClick={() => invite('link')}>{t('friends.share.invite')}</Button>
        </span>
      )} />
      <div className={styles.screen}>
        <IncomingShares />
        {friends.isPending && <SkeletonList rows={4} thumb="round" trailing aria-label={t('friends.loading')} />}
        {friends.isError && !friends.data && <p role="alert">{t('friends.error')}</p>}
        {friends.data?.items.length === 0 && (
          <EmptyState title={t('friends.list.emptyTitle')} art={GHOSTS} action={(
            <span className={styles.actions}>
              <Button variant="fill" onClick={() => invite('link')}>{t('friends.invite.create')}</Button>
              <Button onClick={() => invite('code')}>{t('friends.invite.haveCode')}</Button>
            </span>
          )}><p>{t('friends.list.emptyHint')}</p></EmptyState>
        )}
        {friends.data && friends.data.items.length > 0 && <Board onInvite={() => invite('link')} />}
      </div>
      <InviteSheet open={inviting} onOpenChange={setInviting} tab={tab} onTab={setTab} />
      <VisibilitySheet open={me} onOpenChange={setMe} />
    </>
  );
}
