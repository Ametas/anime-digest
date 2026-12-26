import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Avatar, Button, CheckIcon, Panel, PlusIcon, SkeletonList } from '@anime-hub/ui';
import { TitleCover, useEventText, useOpenTitle } from '../diary';
import { useAddToDiary } from '../search';
import { useFriendsFeed, useRefreshFeed } from './hooks';
import { byDay, timeLabel } from './model';
import styles from './FriendsBoard.module.css';

type Item = components['schemas']['FeedItem'];

/** «+» справа: тайтл друга — себе в планы. Уже в дневнике — отметка вместо кнопки. */
function Plan({ item }: { item: Item }) {
  const { t } = useTranslation('site');
  const add = useAddToDiary();
  const refresh = useRefreshFeed();
  const { id, name } = item.event.title;
  if (item.in_diary || add.isSuccess) return <span role="img" className={styles.have} aria-label={t('friends.feed.inDiary', { name })} title={t('friends.feed.inDiary', { name })}><CheckIcon /></span>;
  return (
    <Button size="icon" className={styles.plan} loading={add.isPending} aria-label={t('friends.feed.plan', { name })} title={t(add.isError ? 'friends.error' : 'friends.feed.plan', { name })}
      onClick={() => add.mutate({ kind: 'title', id }, { onSuccess: refresh })}><PlusIcon /></Button>
  );
}

function Row({ item }: { item: Item }) {
  const { i18n } = useTranslation('site');
  const text = useEventText();
  const { openTitle } = useOpenTitle();
  const { title, at, kind } = item.event;
  return (
    <li className={styles.event} data-row>
      <div className={styles.thumb}><TitleCover title={title} bare compact /></div>
      <div className={styles.what}>
        <span className={styles.by}><Avatar size="xs" name={item.name} seed={item.link_id} /><span>{item.name}</span><time dateTime={at}>{timeLabel(at, i18n.language)}</time></span>
        <Button variant="row" className={styles.eventName} onClick={() => openTitle(title.id)}>{title.name}</Button>
        <span className={styles.change} data-kind={kind}>{text(item.event)}</span>
      </div>
      <Plan item={item} />
    </li>
  );
}

/** «Что нового»: отметки всех друзей, открывших вам ленту, по дням. Кто в неё попадает, решает API. */
export function FriendsFeed() {
  const { t, i18n } = useTranslation('site');
  const feed = useFriendsFeed();
  const items = feed.data?.pages.flatMap((p) => p.items) ?? [];
  if (feed.isPending) return <SkeletonList rows={5} thumb="cover" trailing aria-label={t('friends.feed.loading')} />;
  if (feed.isError && items.length === 0) return <p role="alert">{t('friends.error')}</p>;
  return (
    <Panel flow className={styles.feed}>
      {items.length === 0 && <p>{t('friends.feed.empty')}</p>}
      {byDay(items, new Date(), i18n.language).map((d) => (
        <div key={d.day}>
          <p className={styles.day}>{d.day}</p>
          <ul className={styles.events}>{d.items.map((i) => <Row key={`${i.event.at}-${i.link_id}-${i.event.title.id}-${i.event.kind}`} item={i} />)}</ul>
        </div>
      ))}
      {feed.hasNextPage && <Button size="sm" loading={feed.isFetchingNextPage} onClick={() => void feed.fetchNextPage()}>{t('friends.diary.more')}</Button>}
    </Panel>
  );
}
