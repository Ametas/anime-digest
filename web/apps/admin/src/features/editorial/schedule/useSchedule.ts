import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../../api';
import { digestKey } from '../useDigest';
import { type Channel, editorialKey, scheduleKey } from '../useEditorial';
import type { SchedulePlan } from './plan';

const params = (channel: Channel) => ({ query: { channel } });

export function useSchedule(channel: Channel) {
  return useQuery({
    queryKey: [...scheduleKey, channel],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/editorial/schedule', { signal, params: params(channel) })).data!,
    staleTime: 60_000,
    refetchInterval: 60_000,
  });
}

/** Сохраняет неделю целиком. Дни, время и модели видны и в настройках рубрик, поэтому их экраны перечитываем. */
export function useSaveSchedule(channel: Channel) {
  const client = useQueryClient();
  return useMutation({
    mutationKey: editorialKey,
    scope: { id: 'editorial' },
    mutationFn: async (body: SchedulePlan) => (await adminApi.PUT('/v1/admin/editorial/schedule', { body, params: params(channel) })).data!,
    onSuccess: async (data) => {
      await client.cancelQueries({ queryKey: scheduleKey });
      client.setQueryData([...scheduleKey, channel], data);
      // пауза и реакции общие: неделю другого канала перечитываем
      void client.invalidateQueries({ queryKey: scheduleKey, predicate: (q) => q.queryKey[3] !== channel });
      void client.invalidateQueries({ queryKey: editorialKey, predicate: (q) => q.queryKey[2] !== scheduleKey[2] });
      void client.invalidateQueries({ queryKey: digestKey });
    },
  });
}
