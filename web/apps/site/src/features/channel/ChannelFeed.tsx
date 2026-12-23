import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Placeholder, SkeletonList } from '@anime-hub/ui';
import { PostCard } from './PostCard';
import { DigestSheet } from './DigestSheet';
import { useChannel, useIssue } from './hooks';
import styles from './Channel.module.css';

/** Лента паблика: последние посты, старые — по кнопке. */
export function ChannelFeed() {
  const { t } = useTranslation('site');
  const q = useChannel();
  if (q.isPending) return <SkeletonList rows={4} aria-label={t('home.news.loading')} />;
  if (!q.data) return <p role="alert">{t('home.news.error')}</p>;
  const posts = q.data.pages.flatMap((page) => page.posts);
  if (posts.length === 0) return <EmptyState title={t('home.news.empty')} />;
  return (
    <div className={styles.feed}>
      {posts.map((post) => <PostCard key={post.id} post={post} />)}
      {q.hasNextPage && <Button loading={q.isFetchingNextPage} onClick={() => void q.fetchNextPage()}>{t('home.news.older')}</Button>}
    </div>
  );
}

/** Утренний дайджест паблика: нажатие на карточку открывает тайтлы дня. Пока выпуска нет, на его месте пояснение. */
export function MorningDigest() {
  const { t } = useTranslation('site');
  const q = useChannel();
  const [issue, setIssue] = useIssue();
  const digest = q.data?.pages[0]?.digest;
  if (q.isPending) return <SkeletonList rows={2} aria-label={t('home.news.loading')} />;
  if (digest) {
    return (
      <>
        <PostCard post={digest} label={t('home.digests.morning')} onOpen={() => setIssue(digest.id)} />
        <DigestSheet id={digest.id} open={issue === digest.id} onClose={() => setIssue(null)} />
      </>
    );
  }
  return <Placeholder title={t('home.digests.morning')} label={t('home.digests.waiting')}>{t(q.isError ? 'home.news.error' : 'home.digests.none')}</Placeholder>;
}
