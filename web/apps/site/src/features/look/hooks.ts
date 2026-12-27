import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';
import { START_KEYS, WITH_PROFILE } from '../../startKeys';

/** Выбор администратора: праздник, сезон, разрешены ли эффекты. Пока не пришёл (или сбой) — сайт ведёт себя «по календарю и датам», без запретов. `guest` — страница входа:
 * сессии нет, тот же выбор отдаёт публичная ручка. */
export function useAppearance(guest = false) {
  return useQuery({
    queryKey: START_KEYS.appearance,
    queryFn: async ({ signal }) => (await createSiteClient().GET(guest ? '/v1/public/appearance' : '/v1/site/appearance', { signal })).data!,
    staleTime: 5 * 60_000,
    ...WITH_PROFILE,
    retry: 1,
  });
}

/** Система просит «уменьшить движение»: эффекты и анимации входа выключаются. */
export function prefersReducedMotion(): boolean {
  return typeof window !== 'undefined' && typeof window.matchMedia === 'function' && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}
