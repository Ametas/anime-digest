import { ApiError, type components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { EmptyState, PageHeader, Section, SkeletonCards } from '@anime-hub/ui';
import { Link } from 'react-router';
import type { Media } from '../media';
import { CoverCard, useDocumentTitle } from '../title';
import { CatalogFilters } from './CatalogFilters';
import { choiceOf, isEmpty } from './choice';
import { useRealAddress, useSelection, useShelf, useShelves } from './hooks';
import { catalogPath } from './paths';
import styles from './Catalog.module.css';

type Shelf = components['schemas']['CatalogShelf'];
type ShelfTitle = components['schemas']['ShelfTitle'];

/** Строка под карточкой: у сезона — день премьеры, у франшизы — сколько серий. */
function useNote(kind: Shelf['kind']) {
  const { t, i18n } = useTranslation('site');
  return ({ title, aired_on }: ShelfTitle) => {
    if (kind === 'franchise') return title.episodes_total && title.episodes_total > 1 ? t('schedule.count', { count: title.episodes_total }) : undefined;
    if (kind !== 'season' || !aired_on) return undefined;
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
  return lists.map((x, i) => <Section key={x.label} title={x.label} aside={i === 0 && shelf.approximate ? t('catalog.approximate') : undefined}><Grid kind={shelf.kind} items={x.items} label={x.label} /></Section>);
}

function Items({ shelf }: { shelf: Shelf }) {
  if (shelf.kind === 'franchise') return <Parts shelf={shelf} />;
  return <Grid kind={shelf.kind} items={shelf.items} label={shelf.title} />;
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
 * Страница открытого каталога: раздел (`/anime`, `/manga`), сезон, жанр, франшиза или подборка по условиям из адреса. Заголовок и подпись пишет API — те
 * же, что в HTML для поисковиков. Пояснений нет: список говорит сам за себя.
 */
export function ShelfScreen({ media, address, search }: { media: Media; address: string; search: URLSearchParams }) {
  const { t } = useTranslation('site');
  const root = address === media;
  const choice = choiceOf(address, search);
  const picked = root && !isEmpty(choice);
  const page = useShelf(address, !picked);
  const selection = useSelection(media, choice, picked);
  const shelf = picked ? selection : page;
  useRealAddress(media, address, shelf.data);
  useDocumentTitle(shelf.data?.title, shelf.data?.title ?? '', t('title'));

  const missing = shelf.error instanceof ApiError && shelf.error.status < 500;
  const title = shelf.data?.title ?? t(`catalog.root.${media}`);
  const body = () => {
    if (shelf.isError) return <EmptyState title={t(missing ? 'catalog.notFound.title' : 'catalog.error')}>{missing && t('catalog.notFound.hint')}</EmptyState>;
    if (!shelf.data) return <SkeletonCards count={12} aria-label={t('catalog.loading')} />;
    if (shelf.data.items.length === 0) return <EmptyState title={t('catalog.empty.title')}>{t('catalog.empty.hint')}</EmptyState>;
    if (root && !picked) return <Section title={t('catalog.popular')}><Items shelf={shelf.data} /></Section>;
    return <Items shelf={shelf.data} />;
  };
  return (
    <div className={styles.page}>
      <div className={styles.head}>
        <Crumbs media={media} root={root} />
        <PageHeader title={title} caption={shelf.data?.caption} />
      </div>
      {!address.includes('/franchise/') && <CatalogFilters media={media} choice={choice} />}
      {body()}
    </div>
  );
}
