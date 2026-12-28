import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { EmptyState, SkeletonCards } from '@anime-hub/ui';
import type { Media } from '../media';
import { CoverCard } from '../title';
import { usePublicSearch } from './hooks';
import styles from './Catalog.module.css';

/** Найденное по всему разделу: выбранные жанры и период на поиск не влияют. */
export function Found({ media, query }: { media: Media; query: string }) {
  const { t } = useTranslation('site');
  const found = usePublicSearch(media, query);
  if (found.isError) return <p role="alert">{t(found.error instanceof ApiError && found.error.status === 429 ? 'landing.catalog.busy' : 'catalog.error')}</p>;
  if (!found.data) return <SkeletonCards count={12} aria-label={t('landing.catalog.searching')} />;
  if (found.data.length === 0) return <EmptyState title={t('landing.catalog.empty', { q: query })} />;
  return (
    <ul className={styles.grid} aria-label={t('catalog.found')} aria-busy={found.isPlaceholderData || undefined}>
      {found.data.map((x) => <CoverCard key={x.id} title={x} />)}
    </ul>
  );
}
