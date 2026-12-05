import { useInfiniteQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';

export const USER_FILTERS = ['all', 'pro', 'free', 'blocked'] as const;
export type UserFilter = (typeof USER_FILTERS)[number];

/** Список пользователей страницами по 25; поиск и фильтр — на стороне API. Следующая страница — по `next_after` последней. */
export function useUserList(q: string, filter: UserFilter) {
  return useInfiniteQuery({
    queryKey: ['admin', 'users', 'list', q, filter],
    initialPageParam: undefined as number | undefined,
    queryFn: async ({ pageParam }) =>
      (await adminApi.GET('/v1/admin/users', { params: { query: { q: q || undefined, filter, after: pageParam, limit: 25 } } })).data!,
    getNextPageParam: (last) => last.next_after ?? undefined,
  });
}
