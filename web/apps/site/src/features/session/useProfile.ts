import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

export const PROFILE_KEY = ['me'] as const;

/** Профиль по сессии (`GET /v1/me`). 401 — сессии нет: повторять бессмысленно, шлюз ведёт на страницу входа. */
export function useProfile() {
  return useQuery({
    queryKey: PROFILE_KEY,
    queryFn: async () => {
      const { data } = await createSiteClient().GET('/v1/me');
      if (!data) throw new Error('profile is empty');
      return data;
    },
    retry: (count, error) => !(error instanceof ApiError && error.status === 401) && count < 2,
    staleTime: 60_000,
  });
}

export const isUnauthorized = (error: unknown) => error instanceof ApiError && error.status === 401;
