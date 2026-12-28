import { ApiError, type components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Section, SkeletonCards } from '@anime-hub/ui';
import { Link } from 'react-router';
import type { Media } from '../media';
import { CoverCard, useDocumentTitle } from '../title';
import { CatalogHead } from './CatalogHead';
import { useShelf, useShelves } from './hooks';
import { catalogPath, WEEK_PATH } from './paths';
import { ShelfLinks } from './ShelfLinks';
import styles from './Catalog.module.css';

type Shelf = components['schemas']['CatalogShelf'];
type ShelfTitle = components['schemas']['ShelfTitle'];

/** Сколько ссылок видно сразу: сезонов — три года, жанров — самые большие. */
const SEASONS = 12;
const GENRES = 24;

/** Строка под карточкой: у сезона — день премьеры, у жанра и раздела — жанры. */
function useNote(kind: Shelf['kind']) {
  const { t, i18n } = useTranslation('site');
  return ({ aired_on, genres }: ShelfTitle) => {
    if (kind !== 'season') return genres.join(', ');
    if (!aired_on) return undefined;
    return t('catalog.premiere', { date: new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(new Date(aired_on)) });
  };
}

function Items({ shelf }: { shelf: Shelf }) {
  const { t } = useTranslation('site');
  const note = useNote(shelf.kind);
  return (
    <>
      <ol className={styles.grid} aria-label={shelf.title}>
        {shelf.items.map((x, i) => <CoverCard key={x.title.id} title={x.title} note={note(x)} order={shelf.kind === 'genre' ? i + 1 : undefined} />)}
      </ol>
      {shelf.kind && shelf.total > shelf.items.length && <p className={styles.muted}>{t('catalog.shown', { shown: shelf.items.length, total: shelf.total })}</p>}
    </>
  );
}

/** Крошки: с полки — в раздел, из раздела — в соседний (манга может быть выключена, тогда ссылки нет). */
function Crumbs({ media, root }: { media: Media; root: boolean }) {
  const { t } = useTranslation('site');
  const other: Media = media === 'anime' ? 'manga' : 'anime';
  const target = root ? other : media;
  const known = useShelves(target);
  if (!known.isSuccess) return null;
  return <Link to={catalogPath(target)}>{t(`catalog.root.${target}`)}</Link>;
}

/**
 * Полка открытого каталога: раздел (`/anime`, `/manga`), сезон или жанр. Заголовок и вступление пишет API — те же, что в HTML для поисковиков.
 * Ниже — ссылки на остальные полки.
 */
export function ShelfScreen({ media, address }: { media: Media; address: string }) {
  const { t } = useTranslation('site');
  const shelf = useShelf(address);
  const known = useShelves(media);
  const root = address === media;
  useDocumentTitle(shelf.data?.title, shelf.data?.title ?? '', t('title'));

  if (shelf.isError) {
    const missing = shelf.error instanceof ApiError && shelf.error.status === 404;
    return <EmptyState title={t(missing ? 'catalog.notFound.title' : 'catalog.error')}>{missing && t('catalog.notFound.hint')}</EmptyState>;
  }
  if (!shelf.data) return <SkeletonCards count={12} aria-label={t('catalog.loading')} />;
  const { kind, slug, title, intro } = shelf.data;
  const seasons = known.data && known.data.seasons.length > 0 && (
    <Section title={t('catalog.seasons')}>
      <ShelfLinks media={media} kind="season" items={known.data.seasons} limit={SEASONS} current={kind === 'season' ? slug : null} label={t('catalog.seasons')} />
    </Section>
  );
  const genres = known.data && (
    <Section title={t('catalog.genres')}>
      <ShelfLinks media={media} kind="genre" items={known.data.genres} limit={GENRES} current={kind === 'genre' ? slug : null} label={t('catalog.genres')} />
    </Section>
  );
  return (
    <div className={styles.page}>
      <CatalogHead crumb={<Crumbs media={media} root={root} />} title={title} intro={intro}>
        {root && media === 'anime' && <Button asChild><Link to={WEEK_PATH}>{t('catalog.week')}</Link></Button>}
      </CatalogHead>
      {root && seasons}
      {root && genres}
      {root ? <Section title={t('catalog.popular')}><Items shelf={shelf.data} /></Section> : <Items shelf={shelf.data} />}
      {!root && (kind === 'season' ? <>{seasons}{genres}</> : <>{genres}{seasons}</>)}
    </div>
  );
}
