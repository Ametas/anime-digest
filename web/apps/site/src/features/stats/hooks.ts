import { createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, useQuery } from '@tanstack/react-query';

export const PERIODS = ['month', 'year', 'all'] as const;
export type Period = (typeof PERIODS)[number];

/** Статистика дневника за период; при смене периода прошлые числа остаются на экране, пока приходят новые. */
export function useStats(period: Period) {
  return useQuery({
    queryKey: ['stats', period],
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/stats', { params: { query: { period } } })).data!,
    placeholderData: keepPreviousData,
  });
}
