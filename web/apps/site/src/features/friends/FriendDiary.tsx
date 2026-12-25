import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, Segmented, SkeletonList } from '@anime-hub/ui';
import { useState } from 'react';
import { Link } from 'react-router';
import { TitleCover, useOpenTitle } from '../diary';
import { MediaSwitch, useMedia, wordsFor } from '../media';
import { type Status, useFriend, useFriendDiary } from './hooks';
import styles from './Friends.module.css';
import { FriendProgress } from './FriendProgress';

const STATUSES = ['all', 'watching', 'planned', 'completed', 'on_hold', 'dropped'] as const;

/**
 * Дневник друга по уровню, который он вам выдал: записи по недавним изменениям, фильтр по статусу, оценки — только если открыты.
 * Раздел («Аниме / Манга») и слова — как в своём дневнике. Нажатие на запись открывает карточку тайтла (у вас в дневнике он может быть или нет). Закрытый дневник и пропавший друг объясняются словами.
 */
export function FriendDiary({ linkId }: { linkId: number }) {
  const { t } = useTranslation('site');
  const friend = useFriend(linkId);
  const [status, setStatus] = useState<(typeof STATUSES)[number]>('all');
  const { media } = useMedia();
  const context = wordsFor(media);
  const diary = useFriendDiary(linkId, media, status === 'all' ? null : (status as Status));
  const { openTitle } = useOpenTitle();
  if (friend.isError) {
    const gone = friend.error instanceof ApiError && friend.error.status === 404;
    return <EmptyState title={t(gone ? 'friends.diary.gone' : 'friends.error')} action={<Button asChild><Link to="/friends">{t('friends.diary.back')}</Link></Button>} />;
  }
  const access = diary.data?.pages[0]?.access;
  const counts = diary.data?.pages[0]?.counts;
  const items = diary.data?.pages.flatMap((p) => p.items) ?? [];
  const label = (s: (typeof STATUSES)[number]) => (s === 'all' ? t('friends.diary.all') : t(`diary.status.${s}`, { context }));
  return (
    <div className={styles.page}>
      <p className={styles.sub}>
        <Button asChild size="sm"><Link to="/friends">{t('friends.diary.back')}</Link></Button>
        {access && <Badge tone={access === 'none' ? 'off' : 'lav'}>{t('friends.row.theyShow', { level: t(`friends.level.${access}`).toLowerCase() })}</Badge>}
      </p>
      {diary.isPending && <SkeletonList rows={5} thumb="cover" trailing aria-label={t('friends.loading')} />}
      {diary.isError && <p role="alert">{t('friends.error')}</p>}
      {access === 'none' && <EmptyState title={t('friends.diary.closedTitle')}><p>{t('friends.diary.closedHint')}</p></EmptyState>}
      {access && access !== 'none' && (
        <>
          <MediaSwitch />
          <Segmented variant="pills" aria-label={t('friends.diary.filter')} value={status} onValueChange={setStatus}
            options={STATUSES.map((s) => ({ value: s, label: counts && s !== 'all' ? `${label(s)} · ${counts[s]}` : label(s) }))} />
          {items.length === 0 && !diary.isFetching && <EmptyState title={t('friends.diary.emptyTitle')} />}
          <ul className={styles.entries}>
            {items.map((e) => (
              <li key={e.title.id} className={styles.entry}>
                <TitleCover title={e.title} className={styles.thumb} bare />
                <div className={styles.who}>
                  <Button variant="row" className={styles.name} onClick={() => openTitle(e.title.id)}>{e.title.name}</Button>
                  <span className={styles.sub}>
                    <Badge>{label(e.status)}</Badge>
                    <FriendProgress of={e} />
                    {e.rating != null && <b className={styles.rating} aria-label={t('friends.ofTitle.ratingLabel', { rating: e.rating })}>{e.rating}</b>}
                  </span>
                </div>
              </li>
            ))}
          </ul>
          {diary.hasNextPage && <Button loading={diary.isFetchingNextPage} onClick={() => void diary.fetchNextPage()}>{t('friends.diary.more')}</Button>}
        </>
      )}
    </div>
  );
}
