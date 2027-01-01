import { type components, createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, mutationOptions, type QueryClient, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { type Media, mediaQuery } from '../media/model';
import { type AddTarget, fromSourceHit, type Group, type Hit, MIN_QUERY, toGroups } from './model';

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
  /** Итог: `ok`, `empty`, `unavailable`, `rate_limited` (у каталога только первые два). */
  status: 'ok' | 'empty' | 'unavailable' | 'rate_limited';
  retryable: boolean;
  /** Через сколько секунд повторять, если источник или квота сказали. */
  retryAfter: number | null;
  attribution: string | null;
  hasMore: boolean;
}

/** Где искать, решает API: сначала каталог, а если там пусто — источник по умолчанию. */
export const ANYWHERE = 'anywhere';

/**
 * Поиск в каталоге (`CATALOG`), в источнике по его коду или там, где решит API (`ANYWHERE`); при `group` ответ склеен по франшизам. Пустой `source` —
 * не искать. Прошлый запрос, который ещё идёт, отменяется (сигнал уходит в `fetch`), чтобы устаревшие ответы не тратили лимит впустую.
 */
export function useSearch(source: string, q: string, group: boolean, media: Media = 'anime') {
  return useInfiniteQuery({
    queryKey: [...KEY, 'results', source, q, group, media],
    enabled: q.length >= MIN_QUERY && source !== '',
    initialPageParam: { page: 1, source: source === ANYWHERE ? undefined : source },
    placeholderData: keepPreviousData,
    queryFn: async ({ pageParam, signal }): Promise<SearchResult & { page: number; source: string }> => {
      const query = { ...pageParam, q, limit: PAGE, group: group || undefined, media: mediaQuery(media) };
      const found = (await createSiteClient().GET('/v1/catalog/source-search', { params: { query }, signal })).data!;
      const hits = found.items.map(fromSourceHit);
      return {
        hits, groups: group ? toGroups(found, hits) : [], status: found.status, retryable: found.retryable, retryAfter: found.retry_after_secs ?? null,
        attribution: found.attribution?.text ?? null, hasMore: found.has_more, page: found.page, source: found.source,
      };
    },
    // следующие страницы — оттуда же, где нашлась первая
    getNextPageParam: (last) => (last.hasMore ? { page: last.page + 1, source: last.source } : undefined),
  });
}

/** Что обновить после добавления в дневник: результаты поиска и карточки источника (метка «В дневнике»), записи дневника; источники и настройки — нет. */
function refreshAfterAdd(queryClient: QueryClient) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: KEY, predicate: (q) => q.queryKey[1] !== 'sources' }),
    queryClient.invalidateQueries({ queryKey: ['diary'], predicate: (q) => !['settings', 'list-view'].includes(String(q.queryKey[1])) }),
  ]);
}

export type NewEntry = AddTarget & { status?: components['schemas']['Status']; progress?: number; rating?: number };

/**
 * Добавление в дневник; по умолчанию «в планах». Для тайтла каталога можно сразу задать статус, серию и оценку («Уже смотрел»). С серией без
 * статуса статус выбирает API: «в планах» вместе с прогрессом он отвергает.
 */
export function addToDiaryOptions(queryClient: QueryClient) {
  return mutationOptions({
    mutationFn: async (target: NewEntry) => {
      const client = createSiteClient();
      const body = { status: target.status ?? (target.progress == null ? ('planned' as const) : undefined), progress: target.progress };
      if (target.kind === 'title') return (await client.POST('/v1/me/diary/entries', { body: { ...body, rating: target.rating, title_id: target.id } })).data!;
      return (await client.POST('/v1/me/diary/entries/from-source', { body: { ...body, source: target.source, external_id: target.externalId, media: target.media } })).data!;
    },
    onSuccess: () => refreshAfterAdd(queryClient),
  });
}

export const useAddToDiary = () => useMutation(addToDiaryOptions(useQueryClient()));

/** Карточка тайтла источника (для тайтла, которого в каталоге может ещё не быть): в нём же описание, жанры и признак «уже в дневнике». */
export function useSourceCard(source: string, externalId: string, media: Media) {
  return useQuery({
    queryKey: [...KEY, 'card', source, externalId, media],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/catalog/source-titles/{source}/{external_id}', { signal, params: { path: { source, external_id: externalId }, query: { media: mediaQuery(media) } } })).data!,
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
