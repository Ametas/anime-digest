import { createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { type Media, mediaQuery } from '../media/model';

export const PERIODS = ['month', 'year', 'all'] as const;
export type Period = (typeof PERIODS)[number];

/** Статистика раздела дневника за период; при смене периода или раздела прошлые числа остаются на экране, пока приходят новые. */
export function useStats(period: Period, media: Media) {
  return useQuery({
    queryKey: ['stats', media, period],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/stats', { params: { query: { period, media: mediaQuery(media) } }, signal })).data!,
    placeholderData: keepPreviousData,
  });
}

/** Активность по дням для карты и серия дней подряд; от периода не зависит. */
export function useActivity(media: Media) {
  return useQuery({
    queryKey: ['stats', media, 'activity'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/activity', { params: { query: { media: mediaQuery(media) } }, signal })).data!,
    placeholderData: keepPreviousData,
    staleTime: 60_000,
  });
}
