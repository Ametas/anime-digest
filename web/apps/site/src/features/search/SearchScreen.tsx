import { useTranslation } from '@anime-hub/i18n';
import { ApiError } from '@anime-hub/api/site';
import { Button, Field, Segmented, toast, useDebounce } from '@anime-hub/ui';
import { useState } from 'react';
import { HitRow } from './HitRow';
import { useAddToDiary, useSearch, useSources } from './hooks';
import { CATALOG, type Hit, MAX_QUERY, MIN_QUERY } from './model';
import styles from './SearchScreen.module.css';

/** Экран поиска: строка, выбор источника, результаты по страницам, добавление в дневник. Лимиты и допуск источников решает API. */
export function SearchScreen() {
  const { t } = useTranslation('site');
  const sources = useSources();
  const [text, setText] = useState('');
  const [chosen, setChosen] = useState<string | null>(null);
  const q = useDebounce(text.trim(), 300);
  const list = sources.data?.sources ?? [];
  // без живых источников остаётся свой каталог: сайт не решает, есть ли поиск, это сообщает API
  const source = chosen ?? sources.data?.default_source ?? (sources.isSuccess ? CATALOG : '');
  const options = list.length > 0 ? list.map((s) => ({ value: s.code, label: s.name })) : [];
  const search = useSearch(source, q);
  const add = useAddToDiary();
  const [pending, setPending] = useState<string | null>(null);

  const onAdd = (hit: Hit) => {
    setPending(hit.key);
    add.mutate(hit.target, {
      onSuccess: () => toast(t('search.added', { name: hit.name })),
      onError: (e) => toast(e instanceof ApiError && e.code === 'limit_exceeded' ? t('search.limit') : e instanceof ApiError && e.code === 'rate_limited' ? t('search.rateLimited') : t('search.addError')),
      onSettled: () => setPending(null),
    });
  };

  const pages = search.data?.pages ?? [];
  const hits = pages.flatMap((p) => p.hits);
  const last = pages.at(-1);
  const ready = q.length >= MIN_QUERY;
  const attribution = pages[0]?.attribution;

  return (
    <div className={styles.screen}>
      <Field label={t('search.label')} hideLabel type="search" value={text} maxLength={MAX_QUERY} placeholder={t('search.placeholder')} autoComplete="off" onChange={(e) => setText(e.target.value)} />
      {options.length > 1 && <Segmented aria-label={t('search.sources')} value={source} onValueChange={setChosen} options={options} />}
      {!ready && <p className={styles.note}>{t('search.hint', { min: MIN_QUERY })}</p>}
      {ready && search.isPending && <p role="status" className={styles.note}>{t('search.loading')}</p>}
      {ready && search.isError && <p role="alert" className={styles.note}>{t('search.error')}</p>}
      {ready && last?.status === 'empty' && <p className={styles.note}>{t('search.empty')}</p>}
      {ready && (last?.status === 'unavailable' || last?.status === 'rate_limited') && (
        <p role="alert" className={styles.note}>
          {t(last.status === 'unavailable' ? 'search.unavailable' : 'search.rateLimited')}
          {last.retryable && <Button size="sm" onClick={() => search.refetch()}>{t('search.retry')}</Button>}
        </p>
      )}
      {hits.length > 0 && (
        <ul className={styles.list}>{hits.map((h) => <HitRow key={h.key} hit={h} adding={pending === h.key} onAdd={onAdd} />)}</ul>
      )}
      {search.hasNextPage && <Button loading={search.isFetchingNextPage} onClick={() => search.fetchNextPage()}>{t('search.more')}</Button>}
      {attribution && <p className={styles.attribution}>{t('search.attribution', { text: attribution })}</p>}
    </div>
  );
}
