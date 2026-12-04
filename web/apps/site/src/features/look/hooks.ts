import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

/** Выбор администратора: праздник, сезон, разрешены ли эффекты. Пока не пришёл (или сбой) — сайт ведёт себя «по календарю и датам», без запретов. */
export function useAppearance() {
  return useQuery({
    queryKey: ['site', 'appearance'],
    queryFn: async () => (await createSiteClient().GET('/v1/site/appearance')).data!,
    staleTime: 5 * 60_000,
    retry: 1,
  });
}

/** Система просит «уменьшить движение»: эффекты и анимации входа выключаются. */
export function prefersReducedMotion(): boolean {
  return typeof window !== 'undefined' && typeof window.matchMedia === 'function' && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}
