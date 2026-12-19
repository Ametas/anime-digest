import { createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useEffect, useState } from 'react';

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

/** Короче этого поиск не идёт: API ответит 400, а гостю показываем популярное. */
export const PUBLIC_SEARCH_MIN = 2;

/** Поиск по всему каталогу без входа (только база, без внешних источников; лимит по IP и кеш — на стороне API).
 *  Пока ответ на новую строку не пришёл, показывается прежний (`keepPreviousData`), чтобы карточки не мигали скелетоном на каждой букве. */
export function usePublicSearch(query: string) {
  const q = query.trim();
  return useQuery({
    queryKey: ['landing', 'search', q.toLowerCase()],
    enabled: q.length >= PUBLIC_SEARCH_MIN,
    retry: false,
    staleTime: 10 * 60_000,
    placeholderData: keepPreviousData,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/titles/search', { params: { query: { q } }, signal });
      if (!data) throw error ?? new Error('search');
      return data.items;
    },
  });
}

/** Доля прокрутки страницы 0…1. Читается не чаще кадра (`requestAnimationFrame`), слушатель пассивный. */
export function useScrollProgress(): number {
  const [progress, setProgress] = useState(0);
  useEffect(() => {
    let raf = 0;
    const read = () => {
      raf = 0;
      const max = document.documentElement.scrollHeight - window.innerHeight;
      setProgress(max > 0 ? Math.min(1, Math.max(0, window.scrollY / max)) : 0);
    };
    const schedule = () => {
      if (!raf) raf = requestAnimationFrame(read);
    };
    read();
    window.addEventListener('scroll', schedule, { passive: true });
    window.addEventListener('resize', schedule);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('scroll', schedule);
      window.removeEventListener('resize', schedule);
    };
  }, []);
  return progress;
}

/** Плавно прокрутить к разделу страницы по id (без анимации, если система просит уменьшить движение). */
export function scrollToSection(id: string, still: boolean): void {
  document.getElementById(id)?.scrollIntoView({ behavior: still ? 'auto' : 'smooth', block: 'start' });
}
