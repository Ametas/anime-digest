import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../../api';
import { digestKey } from '../useDigest';
import { editorialKey, scheduleKey } from '../useEditorial';
import type { SchedulePlan } from './plan';

export function useSchedule() {
  return useQuery({
    queryKey: scheduleKey,
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/editorial/schedule', { signal })).data!,
    staleTime: 60_000,
  });
}

/** Сохраняет неделю целиком. Дни, время и модели видны и в настройках рубрик, поэтому их экраны перечитываем. */
export function useSaveSchedule() {
  const client = useQueryClient();
  return useMutation({
    mutationKey: editorialKey,
    scope: { id: 'editorial' },
    mutationFn: async (body: SchedulePlan) => (await adminApi.PUT('/v1/admin/editorial/schedule', { body })).data!,
    onSuccess: async (data) => {
      await client.cancelQueries({ queryKey: scheduleKey });
      client.setQueryData(scheduleKey, data);
      void client.invalidateQueries({ queryKey: editorialKey, predicate: (q) => q.queryKey[2] !== scheduleKey[2] });
      void client.invalidateQueries({ queryKey: digestKey });
    },
  });
}
