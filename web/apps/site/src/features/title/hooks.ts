import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

/** «С этим смотрят» для страницы тайтла: похожие по спискам Shikimori, только видимые тайтлы каталога. Сбой не мешает странице. */
export function useSimilar(id: number) {
  return useQuery({
    queryKey: ['title', 'similar', id],
    retry: false,
    staleTime: 10 * 60_000,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/catalog/titles/{id}/similar', { signal, params: { path: { id } } });
      if (!data) throw error ?? new Error('similar');
      return data;
    },
  });
}
