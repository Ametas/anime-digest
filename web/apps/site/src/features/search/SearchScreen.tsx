import { useTranslation } from '@anime-hub/i18n';
import { ApiError } from '@anime-hub/api/site';
import { Button, Chip, EmptyState, SearchField, toast, useDebounce } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import { HitRow } from './HitRow';
import { useAddToDiary, useSearch, useSources } from './hooks';
import { CATALOG, type Hit, MAX_QUERY, MIN_QUERY } from './model';
import { SearchSkeleton } from './SearchSkeleton';
import { Suggestions } from './Suggestions';
import { useRecent } from './useRecent';
import styles from './SearchScreen.module.css';

/** Экран поиска: строка, чипы источников, подсказки, результаты по страницам, добавление в дневник. Лимиты и допуск источников решает API. */
export function SearchScreen() {
  const { t } = useTranslation('site');
  const sources = useSources();
  const [text, setText] = useState('');
  const [chosen, setChosen] = useState<string | null>(null);
  const q = useDebounce(text.trim(), 300);
  const [recent, remember] = useRecent();
  const list = sources.data?.sources ?? [];
  // без живых источников остаётся свой каталог: сайт не решает, есть ли поиск, это сообщает API
  const source = chosen ?? sources.data?.default_source ?? (sources.isSuccess ? CATALOG : '');
  const search = useSearch(source, q);
  const add = useAddToDiary();
  const [pending, setPending] = useState<string | null>(null);

  const examples = t('search.typer', { returnObjects: true }) as string[];
  const pages = search.data?.pages ?? [];
  const hits = pages.flatMap((p) => p.hits);
  const last = pages.at(-1);
  const ready = q.length >= MIN_QUERY;
  const attribution = pages[0]?.attribution;
  const found = ready && last?.status === 'ok' && hits.length > 0;
  // запрос запоминается, когда по нему что-то нашлось
  useEffect(() => { if (found) remember(q); }, [found, q]); // eslint-disable-line react-hooks/exhaustive-deps

  const onAdd = (hit: Hit) => {
    setPending(hit.key);
    add.mutate(hit.target, {
      onSuccess: () => toast(t('search.added', { name: hit.name })),
      onError: (e) => toast(e instanceof ApiError && e.code === 'limit_exceeded' ? t('search.limit') : e instanceof ApiError && e.code === 'rate_limited' ? t('search.rateLimited') : t('search.addError')),
      onSettled: () => setPending(null),
    });
  };

  return (
    <div>
      <SearchField label={t('search.label')} clearLabel={t('search.clear')} shortcut="/" typer={examples} value={text} onValueChange={setText} maxLength={MAX_QUERY} placeholder={t('search.placeholder')} />
      {list.length > 1 && (
        <div className={styles.chips} role="group" aria-label={t('search.sources')}>
          {list.map((s) => <Chip key={s.code} pressed={s.code === source} onPressedChange={() => setChosen(s.code)}>{s.name}</Chip>)}
        </div>
      )}
      {!ready && <Suggestions recent={recent} onPick={setText} />}
      {ready && search.isPending && <SearchSkeleton />}
      {ready && search.isError && <p role="alert" className={styles.note}>{t('search.error')}</p>}
      {ready && last?.status === 'empty' && <EmptyState title={t('search.emptyTitle')}>{t('search.emptyHint')}</EmptyState>}
      {ready && (last?.status === 'unavailable' || last?.status === 'rate_limited') && (
        <p role="alert" className={styles.note}>
          {t(last.status === 'unavailable' ? 'search.unavailable' : 'search.rateLimited')}
          {last.retryable && <Button size="sm" onClick={() => search.refetch()}>{t('search.retry')}</Button>}
        </p>
      )}
      {hits.length > 0 && (
        <>
          <p className={styles.count}>{t(search.hasNextPage ? 'search.foundMore' : 'search.found', { count: hits.length })}</p>
          <ul className={styles.list}>{hits.map((h) => <HitRow key={h.key} hit={h} query={q} adding={pending === h.key} onAdd={onAdd} />)}</ul>
        </>
      )}
      {search.hasNextPage && <Button loading={search.isFetchingNextPage} onClick={() => search.fetchNextPage()}>{t('search.more')}</Button>}
      {attribution && <p className={styles.attribution}>{t('search.attribution', { text: attribution })}</p>}
    </div>
  );
}
