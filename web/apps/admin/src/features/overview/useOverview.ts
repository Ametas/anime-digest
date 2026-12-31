import { useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';

/** Сводка: числа для «Сегодня» и счётчик карантина в меню. */
export function useOverview() {
  return useQuery({
    queryKey: ['admin', 'overview'],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/overview', { signal })).data!,
    staleTime: 30_000,
    refetchInterval: 60_000,
  });
}
