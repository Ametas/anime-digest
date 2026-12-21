import type { components } from '@anime-hub/api/admin';
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

type Schema = components['schemas'];
export type EditorialSettings = Schema['EditorialSettings'];
export type EditorialPost = Schema['EditorialPost'];
export type EditorialStatus = Schema['EditorialStatus'];
type EditorialGenerate = Schema['EditorialGenerate'];

export const EDITORIAL_PROMPT_LIMIT = 1200;
const key = ['admin', 'editorial'] as const;
const preparing = new Set(['queued', 'preparing', 'ready', 'testing', 'reviewing', 'publish_ready', 'publishing']);

export function useEditorial() {
  return useQuery({
    queryKey: key,
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/editorial', { signal })).data!,
    refetchInterval: ({ state }) => {
      const current = state.data;
      if (current?.posts.some((p) => preparing.has(p.state))) return 5000;
      if (current?.posts.some((p) => ['approved', 'waiting'].includes(p.state))) return 30_000;
      return current?.settings.mode === 'moderated' ? 300_000 : false;
    },
  });
}

// Обе операции заменяют снимок целиком. Даже одновременные клики обрабатываем по порядку.
const mutation = { mutationKey: key, scope: { id: 'editorial' } };

export function useEditorialBusy() {
  return useIsMutating({ mutationKey: key }) > 0;
}

function useUpdate() {
  const client = useQueryClient();
  return async (data: EditorialStatus) => {
    await client.cancelQueries({ queryKey: key });
    client.setQueryData(key, data);
  };
}

export function useSaveEditorial() {
  return useMutation({
    ...mutation,
    mutationFn: async (body: EditorialSettings) => (await adminApi.PUT('/v1/admin/editorial', { body })).data!,
    onSuccess: useUpdate(),
  });
}

export function useGenerateEditorial() {
  return useMutation({
    ...mutation,
    mutationFn: async (body: EditorialGenerate) => (await adminApi.POST('/v1/admin/editorial/generate', { body })).data!,
    onSuccess: useUpdate(),
  });
}
