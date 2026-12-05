import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState } from '@anime-hub/ui';
import type { UseInfiniteQueryResult } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { GroupRow } from './GroupRow';
import { HitRow } from './HitRow';
import type { SearchResult } from './hooks';
import { type Group, type Hit, isFranchise } from './model';
import { RateLimitNote } from './RateLimitNote';
import styles from './SearchScreen.module.css';

interface Props {
  search: UseInfiniteQueryResult<{ pages: (SearchResult & { next: number })[] }>;
  q: string;
  /** Человек ещё печатает: показанное устарело и приглушается, пока не придёт ответ на новый запрос. */
  typing: boolean;
  /** Ключ добавляемой строки (результата или франшизы). */
  adding: string | null;
  onAdd: (hit: Hit) => void;
  onOpen: (hit: Hit) => void;
  onOpenGroup: (group: Group) => void;
  onAddGroup: (group: Group) => void;
  /** Не показывать «ничего не найдено»: ниже идёт запасной поиск у источника, он сам объяснит. */
  quietEmpty?: boolean;
  /** Что показать под списком (например, «Не нашли? Искать у источника»). */
  footer?: ReactNode;
}

/** Результаты поиска: сообщения о состоянии источника, список тайтлов или франшиз, «Показать ещё» и атрибуция источника. */
export function Results({ search, q, typing, adding, onAdd, onOpen, onOpenGroup, onAddGroup, quietEmpty, footer }: Props) {
  const { t } = useTranslation('site');
  const pages = search.data?.pages ?? [];
  const last = pages.at(-1);
  const hits = pages.flatMap((p) => p.hits);
  const groups = pages.flatMap((p) => p.groups);
  const attribution = pages[0]?.attribution;
  const hitRow = (h: Hit) => <HitRow key={h.key} hit={h} query={q} adding={adding === h.key} onAdd={onAdd} onOpen={onOpen} />;
  const count = groups.length > 0 ? groups.length : hits.length;
  return (
    <div aria-busy={typing} className={typing ? styles.stale : undefined}>
      {search.isError && <p role="alert" className={styles.note}>{t('search.error')}</p>}
      {last?.status === 'empty' && !quietEmpty && <EmptyState title={t('search.emptyTitle')}>{t('search.emptyHint')}</EmptyState>}
      {last?.status === 'unavailable' && (
        <p role="alert" className={styles.note}>
          {t('search.unavailable')}
          {last.retryable && <Button size="sm" onClick={() => search.refetch()}>{t('search.retry')}</Button>}
        </p>
      )}
      {last?.status === 'rate_limited' && <RateLimitNote key={q} seconds={last.retryAfter} onRetry={() => void search.refetch()} />}
      {count > 0 && (
        <>
          <p className={styles.count}>{t(search.hasNextPage ? 'search.foundMore' : 'search.found', { count })}</p>
          <ul className={styles.list}>
            {groups.length > 0
              ? groups.map((g) => (isFranchise(g) || !g.lead
                ? <GroupRow key={g.key} group={g} adding={adding === g.key} onOpen={onOpenGroup} onAddAll={onAddGroup} />
                : hitRow(g.lead)))
              : hits.map(hitRow)}
          </ul>
        </>
      )}
      {search.hasNextPage && <Button loading={search.isFetchingNextPage} onClick={() => search.fetchNextPage()}>{t('search.more')}</Button>}
      {count > 0 && footer}
      {attribution && <p className={styles.attribution}>{t('search.attribution', { text: attribution })}</p>}
    </div>
  );
}
