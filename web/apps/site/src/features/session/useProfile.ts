import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';
import { seedStart } from './start';

export const PROFILE_KEY = ['me'] as const;

/** Профиль по сессии (`GET /v1/me`), а с ним и всё, что нужно первому экрану (`seedStart`). 401 — сессии нет: повторять бессмысленно, шлюз ведёт на страницу входа. */
export function useProfile() {
  return useQuery({
    queryKey: PROFILE_KEY,
    queryFn: async ({ signal, client }) => {
      const askedAt = Date.now();
      const { data } = await createSiteClient().GET('/v1/me', { params: { query: { start: true } }, signal });
      if (!data) throw new Error('profile is empty');
      const { start, ...profile } = data;
      if (start) seedStart(client, start, askedAt);
      return profile;
    },
    retry: (count, error) => !(error instanceof ApiError && error.status === 401) && count < 2,
    // экран внутри шлюза (открытая страница тайтла у гостя) тоже читает профиль: повтор при его монтировании сбросил бы 401 в «загрузку»,
    // шлюз спрятал бы экран, и так по кругу
    retryOnMount: false,
    // У гостя (401) данных нет, и любой перезапрос на миг возвращает профиль в «загрузку»: шлюз прячет страницу и монтирует её заново —
    // при возврате на вкладку лендинг и страница тайтла начинались сначала. Гостя по фокусу и сети не перепроверяем: вход меняет страницу.
    refetchOnWindowFocus: (query) => !isUnauthorized(query.state.error),
    refetchOnReconnect: (query) => !isUnauthorized(query.state.error),
    staleTime: 60_000,
  });
}

export function isUnauthorized(error: unknown): boolean {
  return error instanceof ApiError && error.status === 401;
}

/** Кто смотрит открытый экран: `pending` — проверка входа идёт (данные ещё не грузим), `guest` — сессии нет (401, данные из `/v1/public/*`),
 * `user` — вошёл (или профиль не загрузился по другой причине: тогда личные ручки сами скажут об ошибке). */
export function useViewer(): 'pending' | 'guest' | 'user' {
  const profile = useProfile();
  if (profile.isPending) return 'pending';
  return isUnauthorized(profile.error) ? 'guest' : 'user';
}
