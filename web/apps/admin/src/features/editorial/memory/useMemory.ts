import type { components } from '@anime-hub/api/admin';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../../api';
import { type Channel, memoryKey } from '../useEditorial';

type Schema = components['schemas'];
export type MascotMemory = Schema['MascotMemory'];
export type RememberedPost = Schema['RememberedPost'];

export function useMemory(channel: Channel, enabled: boolean) {
  return useQuery({
    queryKey: [...memoryKey, channel],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/editorial/memory', { signal, params: { query: { channel } } })).data!,
    enabled,
  });
}

/** Забыть пост или вспомнить снова. Из канала он не удаляется. */
export function useForget(channel: Channel) {
  const client = useQueryClient();
  return useMutation({
    mutationKey: memoryKey,
    scope: { id: 'mascot-memory' },
    mutationFn: async (body: Schema['MascotForget']) => (await adminApi.POST('/v1/admin/editorial/memory', { body, params: { query: { channel } } })).data!,
    onSuccess: (data) => client.setQueryData([...memoryKey, channel], data),
  });
}
