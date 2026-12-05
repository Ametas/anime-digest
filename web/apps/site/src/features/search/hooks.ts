import { createSiteClient } from '@anime-hub/api/site';
import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { type AddTarget, CATALOG, fromCatalogItem, fromSourceHit, type Hit, MIN_QUERY } from './model';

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
  /** Итог источника: `ok`, `empty`, `unavailable`, `rate_limited` (поиск по каталогу всегда `ok`/`empty`). */
  status: 'ok' | 'empty' | 'unavailable' | 'rate_limited';
  retryable: boolean;
  attribution: string | null;
  hasMore: boolean;
}

/** Поиск одним хуком: источник `catalog` — свой каталог со сдвигом, остальные — живой поиск по страницам. */
export function useSearch(source: string, q: string) {
  const enabled = q.length >= MIN_QUERY && source !== '';
  return useInfiniteQuery({
    queryKey: [...KEY, 'results', source, q],
    enabled,
    initialPageParam: 1,
    queryFn: async ({ pageParam }): Promise<SearchResult & { next: number }> => {
      const client = createSiteClient();
      if (source === CATALOG) {
        const page = (await client.GET('/v1/catalog/search', { params: { query: { q, limit: PAGE, offset: pageParam - 1 } } })).data!;
        const hits = page.items.map(fromCatalogItem);
        return { hits, status: hits.length || pageParam > 1 ? 'ok' : 'empty', retryable: false, attribution: null, hasMore: page.has_more, next: page.next_offset ?? pageParam - 1 + hits.length + 1 };
      }
      const page = (await client.GET('/v1/catalog/source-search', { params: { query: { source, q, page: pageParam, limit: PAGE } } })).data!;
      return { hits: page.items.map(fromSourceHit), status: page.status, retryable: page.retryable, attribution: page.attribution?.text ?? null, hasMore: page.has_more, next: pageParam + 1 };
    },
    getNextPageParam: (last) => (last.hasMore ? last.next : undefined),
  });
}

/** Добавление в дневник; после него дневник и результаты поиска (метка «В дневнике») берутся заново. */
export function useAddToDiary() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (target: AddTarget) => {
      const client = createSiteClient();
      const body = { status: 'planned' as const };
      if (target.kind === 'title') return (await client.POST('/v1/me/diary/entries', { body: { ...body, title_id: target.id } })).data!;
      return (await client.POST('/v1/me/diary/entries/from-source', { body: { ...body, source: target.source, external_id: target.externalId } })).data!;
    },
    // результаты поиска (метка «В дневнике») и записи дневника берутся заново; список источников и настройки — нет
    onSuccess: () => Promise.all([queryClient.invalidateQueries({ queryKey: [...KEY, 'results'] }), queryClient.invalidateQueries({ queryKey: ['diary'], predicate: (q) => !['settings', 'list-view'].includes(String(q.queryKey[1])) })]),
  });
}
