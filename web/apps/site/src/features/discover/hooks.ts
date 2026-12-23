import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

/** Популярное сегодня со статусом в дневнике. Ключ начинается с `diary`: после изменения записей список перезапрашивается вместе с ними. */
export function usePopularToday() {
  return useQuery({
    queryKey: ['diary', 'popular'],
    staleTime: 10 * 60_000,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/site/popular', { signal })).data!.items,
  });
}

/** Случайные тайтлы. Каждый запрос даёт новые, поэтому сами по себе они не меняются — только по кнопке. */
export function useRandomTitles() {
  return useQuery({
    queryKey: ['random-titles'],
    staleTime: Infinity,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/site/random', { signal })).data!.items,
  });
}
