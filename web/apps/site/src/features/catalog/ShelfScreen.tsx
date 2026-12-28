import { ApiError, type components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Section, SkeletonCards } from '@anime-hub/ui';
import { Link } from 'react-router';
import type { Media } from '../media';
import { CoverCard, useDocumentTitle } from '../title';
import { CatalogHead } from './CatalogHead';
import { useRealAddress, useShelf, useShelves } from './hooks';
import { catalogPath, WEEK_PATH } from './paths';
import { ShelfLinks } from './ShelfLinks';
import styles from './Catalog.module.css';

type Shelf = components['schemas']['CatalogShelf'];
type ShelfTitle = components['schemas']['ShelfTitle'];

/** Сколько ссылок видно сразу: сезонов — три года, жанров — самые большие, франшиз — самые известные. */
const SEASONS = 12;
const GENRES = 24;
const FRANCHISES = 12;

/** Строка под карточкой: у сезона — день премьеры, у франшизы — сколько серий, у жанра и раздела — жанры. */
function useNote(kind: Shelf['kind']) {
  const { t, i18n } = useTranslation('site');
  return ({ title, aired_on, genres }: ShelfTitle) => {
    if (kind === 'franchise') return title.episodes_total && title.episodes_total > 1 ? t('schedule.count', { count: title.episodes_total }) : undefined;
    if (kind !== 'season') return genres.join(', ');
    if (!aired_on) return undefined;
    return t('catalog.premiere', { date: new Intl.DateTimeFormat(i18n.language, { day: 'numeric', month: 'long', timeZone: 'UTC' }).format(new Date(aired_on)) });
  };
}

function Grid({ kind, items, label }: { kind: Shelf['kind']; items: ShelfTitle[]; label: string }) {
  const note = useNote(kind);
  const numbered = kind === 'genre' || kind === 'franchise';
  return (
    <ol className={styles.grid} aria-label={label}>
      {items.map((x, i) => <CoverCard key={x.title.id} title={x.title} note={note(x)} order={numbered ? i + 1 : undefined} />)}
    </ol>
  );
}

/** Порядок просмотра: основная история, затем то, что можно пропустить. Нумерация у каждого списка своя. */
function Parts({ shelf }: { shelf: Shelf }) {
  const { t } = useTranslation('site');
  const lists = [
    { label: t('catalog.main'), items: shelf.items.filter((x) => !x.side) },
    { label: t('catalog.side'), items: shelf.items.filter((x) => x.side) },
  ].filter((x) => x.items.length > 0);
  return lists.map((x) => <Section key={x.label} title={x.label}><Grid kind={shelf.kind} items={x.items} label={x.label} /></Section>);
}

function Items({ shelf }: { shelf: Shelf }) {
  const { t } = useTranslation('site');
  if (shelf.kind === 'franchise') return <Parts shelf={shelf} />;
  return (
    <>
      <Grid kind={shelf.kind} items={shelf.items} label={shelf.title} />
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
 * Полка открытого каталога: раздел (`/anime`, `/manga`), сезон, жанр или франшиза. Заголовок и вступление пишет API — те же, что в HTML для поисковиков.
 * Ниже — ссылки на остальные полки.
 */
export function ShelfScreen({ media, address }: { media: Media; address: string }) {
  const { t } = useTranslation('site');
  const shelf = useShelf(address);
  const known = useShelves(media);
  const root = address === media;
  useRealAddress(media, address, shelf.data);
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
  const franchises = known.data && known.data.franchises.length > 0 && (
    <Section title={t('catalog.franchises')}>
      <ShelfLinks media={media} kind="franchise" items={known.data.franchises} limit={FRANCHISES} current={kind === 'franchise' ? slug : null} label={t('catalog.franchises')} />
    </Section>
  );
  return (
    <div className={styles.page}>
      <CatalogHead crumb={<Crumbs media={media} root={root} />} title={title} intro={intro}>
        {root && media === 'anime' && <Button asChild><Link to={WEEK_PATH}>{t('catalog.week')}</Link></Button>}
      </CatalogHead>
      {root && seasons}
      {root && genres}
      {root && franchises}
      {root ? <Section title={t('catalog.popular')}><Items shelf={shelf.data} /></Section> : <Items shelf={shelf.data} />}
      {kind === 'season' && <>{seasons}{genres}</>}
      {kind === 'genre' && <>{genres}{seasons}</>}
      {kind === 'franchise' && <>{franchises}{genres}</>}
    </div>
  );
}
