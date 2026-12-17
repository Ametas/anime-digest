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
    // экран внутри шлюза (открытая страница тайтла у гостя) тоже читает профиль: повтор при его монтировании сбросил бы 401 в «загрузку»,
    // шлюз спрятал бы экран, и так по кругу
    retryOnMount: false,
    staleTime: 60_000,
  });
}

export const isUnauthorized = (error: unknown) => error instanceof ApiError && error.status === 401;

/** Кто смотрит открытый экран: `pending` — проверка входа идёт (данные ещё не грузим), `guest` — сессии нет (401, данные из `/v1/public/*`),
 * `user` — вошёл (или профиль не загрузился по другой причине: тогда личные ручки сами скажут об ошибке). */
export function useViewer(): 'pending' | 'guest' | 'user' {
  const profile = useProfile();
  if (profile.isPending) return 'pending';
  return isUnauthorized(profile.error) ? 'guest' : 'user';
}
