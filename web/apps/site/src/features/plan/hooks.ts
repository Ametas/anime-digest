import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

/** Мой тариф и фичи с остатками: кеша на стороне API нет, значит и здесь данные не считаем устаревшими дольше минуты. */
export function useEntitlements() {
  return useQuery({
    queryKey: ['plan', 'entitlements'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/entitlements')).data!,
    staleTime: 60_000,
  });
}

/** Тарифы витрины: цены, срок и значения фич приходят из API, в клиенте их нет. */
export function usePlans() {
  return useQuery({
    queryKey: ['plan', 'plans'],
    queryFn: async () => (await createSiteClient().GET('/v1/plans')).data!,
    staleTime: 5 * 60_000,
  });
}
