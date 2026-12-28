import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

/** Популярное каталога для гостевой главной (публичная ручка: видимые тайтлы по числу зрителей, кеш на стороне API). */
export function usePopular() {
  return useQuery({
    queryKey: ['landing', 'popular'],
    retry: false,
    staleTime: 10 * 60_000,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/titles/popular', { signal });
      if (!data) throw error ?? new Error('popular');
      return data.items;
    },
  });
}

/** Плавно прокрутить к разделу страницы по id (без анимации, если система просит уменьшить движение). */
export function scrollToSection(id: string, still: boolean): void {
  document.getElementById(id)?.scrollIntoView({ behavior: still ? 'auto' : 'smooth', block: 'start' });
}
