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

/** Короткие ответы о тайтле: серии и сезоны, продолжение, с чего начать. Личного в них нет, поэтому ручка одна для всех; сбой не мешает странице. */
export function useAnswers(id: number) {
  return useQuery({
    queryKey: ['title', 'answers', id],
    retry: false,
    staleTime: 10 * 60_000,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/titles/{id}/answers', { signal, params: { path: { id } } });
      if (!data) throw error ?? new Error('answers');
      return data;
    },
  });
}
