import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';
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
