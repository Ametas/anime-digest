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

/** Активность по дням для карты и серия дней подряд; от периода не зависит. */
export function useActivity() {
  return useQuery({
    queryKey: ['stats', 'activity'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/activity')).data!,
    staleTime: 60_000,
  });
}

/** Коллекция за всё время не зависит от скользящих периодов статистики. */
export function useAchievements() {
  return useQuery({
    queryKey: ['stats', 'achievements'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/achievements')).data!,
  });
}
