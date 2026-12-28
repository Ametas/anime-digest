import { ApiError, type components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, PageHeader, SearchField, Section, SkeletonCards, useDebounce } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { Link, useSearchParams } from 'react-router';
import type { Media } from '../media';
import { CoverCard, useDocumentTitle } from '../title';
import { CatalogFilters } from './CatalogFilters';
import { type Choice, choiceOf, isEmpty } from './choice';
import { Found } from './Found';
import { PUBLIC_SEARCH_MIN, useMore, useRealAddress, useSelection, useShelf, useShelves } from './hooks';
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

/** Список полки и кнопка, которая его продолжает. Кеш страниц живёт на сервере по отдельности, поэтому повтор на их стыке убираем. */
function Items({ media, shelf, choice }: { media: Media; shelf: Shelf; choice: Choice }) {
  const { t } = useTranslation('site');
  const more = useMore(media, choice, shelf.items.length);
  if (shelf.kind === 'franchise') return <Parts shelf={shelf} />;
  const items = [...new Map([...shelf.items, ...(more.data?.pages.flatMap((p) => p.items) ?? [])].map((x) => [x.title.id, x])).values()];
  const left = more.data ? more.hasNextPage : shelf.items.length < shelf.total;
  return (
    <>
      <Grid kind={shelf.kind} items={items} label={shelf.title} />
      {more.isError && <p role="alert">{t('catalog.error')}</p>}
      {left && <Button className={styles.more} loading={more.isFetching} onClick={() => void more.fetchNextPage()}>{t('catalog.more')}</Button>}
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

/** Строка поиска и то, что ищем сейчас. Запрос живёт в адресе: возврат со страницы тайтла открывает те же результаты. */
function useSearchLine() {
  const [params, setParams] = useSearchParams();
  const [q, setQ] = useState(params.get('q') ?? '');
  const word = useDebounce(q).trim();
  const saved = params.get('q') ?? '';
  useEffect(() => {
    if (word === saved) return;
    setParams((prev) => {
      const next = new URLSearchParams(prev);
      if (word) next.set('q', word);
      else next.delete('q');
      return next;
    }, { replace: true, preventScrollReset: true });
  }, [word, saved, setParams]);
  return { q, setQ, word: q.trim() && word.length >= PUBLIC_SEARCH_MIN ? word : '' };
}

/**
 * Страница открытого каталога: раздел (`/anime`, `/manga`), сезон, жанр, франшиза или подборка по условиям из адреса. Заголовок и подпись пишет API — те
 * же, что в HTML для поисковиков. Пояснений нет: список говорит сам за себя. Поиск — по всему разделу, поэтому на это время условия и заголовок полки
 * уступают место.
 */
export function ShelfScreen({ media, address, search, focusSearch }: { media: Media; address: string; search: URLSearchParams; focusSearch?: boolean }) {
  const { t } = useTranslation('site');
  const line = useSearchLine();
  const root = address === media;
  const choice = choiceOf(address, search);
  const picked = root && !isEmpty(choice);
  const page = useShelf(address, !picked);
  const selection = useSelection(media, choice, picked);
  const shelf = picked ? selection : page;
  useRealAddress(media, address, shelf.data);
  useDocumentTitle(shelf.data?.title, shelf.data?.title ?? '', t('title'));

  const missing = shelf.error instanceof ApiError && shelf.error.status < 500;
  const own = line.word ? undefined : shelf.data;
  const body = () => {
    if (line.word) return <Found media={media} query={line.word} />;
    if (shelf.isError) return <EmptyState title={t(missing ? 'catalog.notFound.title' : 'catalog.error')}>{missing && t('catalog.notFound.hint')}</EmptyState>;
    if (!shelf.data) return <SkeletonCards count={12} aria-label={t('catalog.loading')} />;
    if (shelf.data.items.length === 0) return <EmptyState title={t('catalog.empty.title')}>{t('catalog.empty.hint')}</EmptyState>;
    const items = <Items media={media} shelf={shelf.data} choice={choice} />;
    return root && !picked ? <Section title={t('catalog.popular')}><div className={styles.page}>{items}</div></Section> : items;
  };
  return (
    <div className={styles.page}>
      <div className={styles.head}>
        <Crumbs media={media} root={root} />
        <PageHeader title={own?.title ?? t(`catalog.root.${media}`)} caption={own?.caption} />
      </div>
      {!address.includes('/franchise/') && (
        <div className={styles.tools}>
          <SearchField compact className={styles.search} label={t(`catalog.search.${media}`)} placeholder={t(`catalog.search.${media}`)} clearLabel={t('catalog.filter.clear')} shortcut="/" focusOnMount={focusSearch} value={line.q} onValueChange={line.setQ} />
          {!line.word && <CatalogFilters media={media} choice={choice} />}
        </div>
      )}
      {body()}
    </div>
  );
}
