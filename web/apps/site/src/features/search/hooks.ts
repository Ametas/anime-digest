import { type components, createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { type AddTarget, CATALOG, fromCatalogItem, fromSourceHit, groupCatalogHits, type Group, type Hit, MIN_QUERY, toGroups } from './model';

const KEY = ['search'] as const;
const PAGE = 20;

/** Источники живого поиска, доступные пользователю; пусто — остаётся поиск по каталогу. */
export function useSources() {
  return useQuery({
    queryKey: [...KEY, 'sources'],
    queryFn: async () => (await createSiteClient().GET('/v1/catalog/sources')).data!,
    staleTime: 5 * 60_000,
  });
}

export interface SearchResult {
  hits: Hit[];
  /** Франшизы страницы (только в режиме «по франшизам»). */
  groups: Group[];
  /** Итог источника: `ok`, `empty`, `unavailable`, `rate_limited` (поиск по каталогу всегда `ok`/`empty`). */
  status: 'ok' | 'empty' | 'unavailable' | 'rate_limited';
  retryable: boolean;
  /** Через сколько секунд повторять, если источник или квота сказали. */
  retryAfter: number | null;
  attribution: string | null;
  hasMore: boolean;
}

/**
 * Поиск одним хуком: источник `catalog` — свой каталог со сдвигом, остальные — живой поиск по страницам; при `group` выдача склеивается по франшизам
 * (у каталога по `franchise_id` результатов, у источника — на стороне API).
 * Прошлый запрос, который ещё идёт, отменяется (сигнал уходит в `fetch`), чтобы устаревшие ответы не тратили лимит впустую.
 */
export function useSearch(source: string, q: string, group: boolean) {
  const enabled = q.length >= MIN_QUERY && source !== '';
  const grouped = group;
  return useInfiniteQuery({
    queryKey: [...KEY, 'results', source, q, grouped],
    enabled,
    initialPageParam: 1,
    placeholderData: keepPreviousData,
    queryFn: async ({ pageParam, signal }): Promise<SearchResult & { next: number }> => {
      const client = createSiteClient();
      if (source === CATALOG) {
        const page = (await client.GET('/v1/catalog/search', { params: { query: { q, limit: PAGE, offset: pageParam - 1 } }, signal })).data!;
        const hits = page.items.map(fromCatalogItem);
        return { hits, groups: grouped ? groupCatalogHits(hits) : [], status: hits.length || pageParam > 1 ? 'ok' : 'empty', retryable: false, retryAfter: null, attribution: null, hasMore: page.has_more, next: page.next_offset ?? pageParam - 1 + hits.length + 1 };
      }
      const page = (await client.GET('/v1/catalog/source-search', { params: { query: { source, q, page: pageParam, limit: PAGE, group: grouped || undefined } }, signal })).data!;
      const hits = page.items.map(fromSourceHit);
      return { hits, groups: grouped ? toGroups(page, hits) : [], status: page.status, retryable: page.retryable, retryAfter: page.retry_after_secs ?? null, attribution: page.attribution?.text ?? null, hasMore: page.has_more, next: pageParam + 1 };
    },
    getNextPageParam: (last) => (last.hasMore ? last.next : undefined),
  });
}

/** Что обновить после добавления в дневник: результаты поиска и карточки источника (метка «В дневнике»), записи дневника; источники и настройки — нет. */
function refreshAfterAdd(queryClient: ReturnType<typeof useQueryClient>) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: KEY, predicate: (q) => q.queryKey[1] !== 'sources' }),
    queryClient.invalidateQueries({ queryKey: ['diary'], predicate: (q) => !['settings', 'list-view'].includes(String(q.queryKey[1])) }),
  ]);
}

/** Добавление в дневник; по умолчанию «в планах». Для тайтла каталога можно сразу задать статус и оценку («Уже смотрел»). */
export function useAddToDiary() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (target: AddTarget & { status?: components['schemas']['Status']; rating?: number }) => {
      const client = createSiteClient();
      const body = { status: target.status ?? ('planned' as const) };
      if (target.kind === 'title') return (await client.POST('/v1/me/diary/entries', { body: { ...body, rating: target.rating, title_id: target.id } })).data!;
      return (await client.POST('/v1/me/diary/entries/from-source', { body: { ...body, source: target.source, external_id: target.externalId } })).data!;
    },
    onSuccess: () => refreshAfterAdd(queryClient),
  });
}

/** Карточка тайтла источника (для тайтла, которого в каталоге может ещё не быть): в нём же описание, жанры и признак «уже в дневнике». */
export function useSourceCard(source: string, externalId: string) {
  return useQuery({
    queryKey: [...KEY, 'card', source, externalId],
    queryFn: async () => (await createSiteClient().GET('/v1/catalog/source-titles/{source}/{external_id}', { params: { path: { source, external_id: externalId } } })).data!,
    staleTime: 60_000,
  });
}

/** Состав франшизы тайтла источника по страницам: сезоны, фильмы и спешлы в порядке выхода. */
export function useSourceFranchise(source: string, externalId: string) {
  return useInfiniteQuery({
    queryKey: [...KEY, 'franchise', source, externalId],
    initialPageParam: 1,
    queryFn: async ({ pageParam, signal }) =>
      (await createSiteClient().GET('/v1/catalog/source-franchise', { params: { query: { source, external_id: externalId, page: pageParam, limit: PAGE } }, signal })).data!,
    getNextPageParam: (last) => (last.has_more ? last.page + 1 : undefined),
    // ответ «лимит» или «источник не отвечает» не держим как свежий: при повторном открытии спрашиваем заново
    staleTime: (query) => (query.state.data?.pages[0]?.status === 'ok' ? 60_000 : 0),
  });
}

/** Добавить в дневник весь состав франшизы, найденной у источника (лимит тарифа API проверяет сам и сообщает `limit_reached`). */
export function useAddSourceFranchise() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({ source, externalId }: { source: string; externalId: string }) =>
      (await createSiteClient().POST('/v1/me/diary/franchises/from-source', { body: { source, external_id: externalId } })).data!,
    onSuccess: () => refreshAfterAdd(queryClient),
  });
}
