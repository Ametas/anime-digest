import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';
import { START_KEYS, WITH_PROFILE } from '../../startKeys';

/** Мой тариф и фичи с остатками (`enabled: false` — на странице входа, где сессии ещё нет): кеша на стороне API нет, значит и здесь данные не считаем устаревшими дольше минуты. */
export function useEntitlements({ enabled = true }: { enabled?: boolean } = {}) {
  return useQuery({
    queryKey: START_KEYS.entitlements,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/entitlements', { signal })).data!,
    staleTime: 60_000,
    ...WITH_PROFILE,
    enabled,
  });
}

/** Тарифы витрины: цены, срок и значения фич приходят из API, в клиенте их нет. `guest` — без входа (публичная ручка, гостевая главная). */
export function usePlans(guest = false) {
  return useQuery({
    queryKey: ['plan', 'plans', guest],
    queryFn: async ({ signal }) => {
      const client = createSiteClient();
      const { data, error } = guest ? await client.GET('/v1/public/plans', { signal }) : await client.GET('/v1/plans', { signal });
      if (!data) throw error ?? new Error('plans');
      return data;
    },
    staleTime: 5 * 60_000,
  });
}
