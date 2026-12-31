import { useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';

/** Состояние сервиса. `every` — как часто перечитывать: на своём экране чаще, в сводке реже. */
export function useSystem(every = 15_000) {
  return useQuery({
    queryKey: ['admin', 'system'],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/system', { signal })).data!,
    refetchInterval: every,
  });
}
