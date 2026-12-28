import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Section, SkeletonCards } from '@anime-hub/ui';
import { useSearchParams } from 'react-router';
import { useOpenTitle } from '../diary/useOpenTitle';
import { useMedia } from '../media';
import { AddToDiary } from '../search';
import { CoverCard } from '../title';
import { CatalogFilters } from './CatalogFilters';
import { choiceOf, isEmpty, ownPath } from './choice';
import { useOwnSelection, useShelves } from './hooks';
import { uniqueTitles } from './uniqueTitles';
import styles from './Catalog.module.css';

/**
 * Каталог вошедшего, пока строка поиска пуста: те же условия и списки, что у гостя, но карточка открывает шторку, а под ней — статус в дневнике или
 * «В дневник».
 */
export function OwnCatalog() {
  const { t } = useTranslation('site');
  const { media } = useMedia();
  const { openTitle } = useOpenTitle();
  const [params] = useSearchParams();
  const known = useShelves(media);
  const asked = choiceOf(media, params);
  // раздел сменили, а такого жанра в нём нет: условие отпадает само
  const choice = { ...asked, genres: asked.genres.filter((g) => known.data?.genres.some((x) => x.slug === g)) };
  const list = useOwnSelection(media, choice, known.isSuccess || known.isError);
  const items = uniqueTitles(list.data?.pages.flatMap((p) => p.items) ?? []);
  const picked = !isEmpty(choice);
  const body = () => {
    if (list.isError) return <p role="alert">{t('catalog.error')}</p>;
    if (!list.data) return <SkeletonCards count={12} aria-label={t('catalog.loading')} />;
    if (items.length === 0) return <EmptyState title={t('catalog.empty.title')}>{t('catalog.empty.hint')}</EmptyState>;
    const title = t(picked ? 'catalog.picked' : 'catalog.popular');
    return (
      <Section title={title} aside={picked ? list.data.pages[0]?.caption : undefined}>
        <div className={styles.page}>
          <ul className={styles.grid} aria-label={title} aria-busy={list.isPlaceholderData || undefined}>
            {items.map((x) => <CoverCard key={x.title.id} title={x.title} onOpen={() => openTitle(x.title.id)} action={<AddToDiary short title={x.title} status={x.status} />} />)}
          </ul>
          {list.hasNextPage && <Button className={styles.more} loading={list.isFetchingNextPage} onClick={() => void list.fetchNextPage()}>{t('catalog.more')}</Button>}
        </div>
      </Section>
    );
  };
  return (
    <div className={styles.page}>
      <CatalogFilters media={media} choice={choice} pathOf={ownPath} />
      {body()}
    </div>
  );
}
