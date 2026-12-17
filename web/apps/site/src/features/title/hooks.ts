import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

/** «С этим смотрят» для страницы тайтла: похожие по спискам Shikimori, только видимые тайтлы каталога. Сбой не мешает странице.
 * `guest` — без входа (публичная ручка). */
export function useSimilar(id: number, guest = false) {
  return useQuery({
    queryKey: ['title', 'similar', id, guest],
    retry: false,
    staleTime: 10 * 60_000,
    queryFn: async ({ signal }) => {
      const client = createSiteClient();
      const { data, error } = guest
        ? await client.GET('/v1/public/titles/{id}/similar', { signal, params: { path: { id } } })
        : await client.GET('/v1/catalog/titles/{id}/similar', { signal, params: { path: { id } } });
      if (!data) throw error ?? new Error('similar');
      return data;
    },
  });
}
