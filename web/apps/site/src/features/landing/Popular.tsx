import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Appear, Button, SearchField, SkeletonCards, useDebounce } from '@anime-hub/ui';
import { useState } from 'react';
import { Link } from 'react-router';
import { catalogPath, ShelfLinks, useShelves } from '../catalog';
import { CoverCard } from '../title';
import { PUBLIC_SEARCH_MIN, usePopular, usePublicSearch } from './hooks';
import styles from './Landing.module.css';

/** Сколько жанров под популярными; остальные — на странице каталога. */
const GENRES = 12;

/** Каталог без входа: пока строка пустая — популярные тайтлы, с двух знаков — поиск по всему каталогу (с паузой ввода).
 *  Каждая карточка ведёт на публичную страницу тайтла. */
export function Popular() {
  const { t } = useTranslation('site');
  const [q, setQ] = useState('');
  const debounced = useDebounce(q);
  const searching = debounced.trim().length >= PUBLIC_SEARCH_MIN;
  const popular = usePopular();
  const shelves = useShelves('anime');
  const found = usePublicSearch(debounced);
  const list = searching ? found : popular;
  const busy = found.error instanceof ApiError && found.error.status === 429;
  return (
    <section id="catalog" className={styles.section} aria-labelledby="landing-catalog">
      <Appear className={styles.head}>
        <h2 id="landing-catalog" className={styles.h2}>{t('landing.catalog.title')}</h2>
        <p className={styles.lead}>{t('landing.catalog.lead')}</p>
      </Appear>
      <Appear delay={90}>
        <SearchField value={q} onValueChange={setQ} label={t('landing.catalog.search')} clearLabel={t('landing.catalog.clear')} placeholder={t('landing.catalog.placeholder')} />
      </Appear>
      {list.isPending ? (
        <SkeletonCards count={8} rail aria-label={t(searching ? 'landing.catalog.searching' : 'landing.catalog.loading')} />
      ) : list.isError ? (
        <p role="alert" className={styles.muted}>{t(busy ? 'landing.catalog.busy' : 'landing.catalog.error')}</p>
      ) : list.data.length > 0 ? (
        <ul className={styles.cards} aria-busy={list.isPlaceholderData || undefined}>
          {list.data.map((x) => <CoverCard key={x.id} title={x} />)}
        </ul>
      ) : (
        <p className={styles.muted}>{t('landing.catalog.empty', { q: debounced.trim() })}</p>
      )}
      {!searching && shelves.data && (
        <div className={styles.shelves}>
          <ShelfLinks media="anime" kind="season" items={shelves.data.fresh} limit={2} label={t('catalog.seasons')} />
          <ShelfLinks media="anime" kind="genre" items={shelves.data.genres.slice(0, GENRES)} limit={GENRES} label={t('catalog.genres')} />
          <Button asChild><Link to={catalogPath('anime')}>{t('landing.catalog.all')}</Link></Button>
        </div>
      )}
    </section>
  );
}
