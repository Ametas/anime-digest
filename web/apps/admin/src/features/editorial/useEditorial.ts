import type { components } from '@anime-hub/api/admin';
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { states } from './states';
import { adminApi } from '../../api';

type Schema = components['schemas'];
export type EditorialSettings = Schema['EditorialSettings'];
export type EditorialPost = Schema['EditorialPost'];
export type EditorialStatus = Schema['EditorialStatus'];
export type Rubric = Schema['EditorialRubric'];
type EditorialGenerate = Schema['EditorialGenerate'];
export type EditorialNote = Schema['EditorialNote'];

export const EDITORIAL_PROMPT_LIMIT = 1200;
const key = ['admin', 'editorial'] as const;
const rubricKey = (rubric: Rubric) => [...key, rubric] as const;
const params = (rubric: Rubric) => ({ query: { rubric } });

export function useEditorial(rubric: Rubric) {
  return useQuery({
    queryKey: rubricKey(rubric),
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/editorial', { signal, params: params(rubric) })).data!,
    refetchInterval: ({ state }) => {
      const current = state.data;
      if (current?.posts.some((p) => states[p.state]?.poll === 'processing')) return 5000;
      if (current?.posts.some((p) => states[p.state]?.poll === 'moderation')) return 30_000;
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
    const queryKey = rubricKey(data.rubric);
    await client.cancelQueries({ queryKey });
    client.setQueryData(queryKey, data);
  };
}

export function useSaveEditorial(rubric: Rubric) {
  return useMutation({
    ...mutation,
    mutationFn: async (body: EditorialSettings) => (await adminApi.PUT('/v1/admin/editorial', { body, params: params(rubric) })).data!,
    onSuccess: useUpdate(),
  });
}

export function useGenerateEditorial(rubric: Rubric) {
  return useMutation({
    ...mutation,
    mutationFn: async (body: EditorialGenerate) => (await adminApi.POST('/v1/admin/editorial/generate', { body, params: params(rubric) })).data!,
    onSuccess: useUpdate(),
  });
}

export function useSendNote() {
  return useMutation({
    ...mutation,
    mutationFn: async (body: EditorialNote) => (await adminApi.POST('/v1/admin/editorial/note', { body })).data!,
    onSuccess: useUpdate(),
  });
}
