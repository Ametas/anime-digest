import { ApiError } from '@anime-hub/api/admin';
import { useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';

/** Кто вошёл. Это же проверка сессии: ответ `401`/`403` значит, что сессия закончилась (простой 30 минут, срок 8 часов). */
export function useAdminMe() {
  return useQuery({
    queryKey: ['admin', 'me'],
    queryFn: async () => (await adminApi.GET('/v1/admin/me')).data!,
    retry: false,
    staleTime: 60_000,
  });
}

export const isSessionGone = (error: unknown) => error instanceof ApiError && (error.status === 401 || error.status === 403 || error.status === 404);
