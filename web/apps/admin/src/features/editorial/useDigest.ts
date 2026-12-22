import type { components } from '@anime-hub/api/admin';
import { type QueryClient, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';
import { historyKey } from './useEditorial';

type Schema = components['schemas'];
export type DigestStatus = Schema['DigestStatus'];

const queryKey = ['admin', 'channel', 'digest'] as const;
const path = '/v1/admin/channel/digest' as const;
const BUSY = ['queued', 'preparing', 'ready', 'testing', 'reviewing', 'approved', 'publishing', 'pin', 'pinning', 'unpin', 'unpinning', 'edit_ready', 'editing'];
export const busy = (state?: string | null) => BUSY.includes(state ?? '');

export function useDigest() {
  return useQuery({
    queryKey,
    queryFn: async ({ signal }) => (await adminApi.GET(path, { signal })).data!,
    refetchInterval: ({ state: { data } }) => (busy(data?.test_state) || busy(data?.daily_state) ? 4000 : data?.enabled ? 300_000 : false),
  });
}

/** Ответ любой операции — свежее состояние дайджеста; в истории появилась новая версия. */
const options = <V>(client: QueryClient, mutationFn: (body: V) => Promise<DigestStatus>) => ({
  mutationKey: queryKey,
  scope: { id: 'digest' },
  mutationFn,
  onSuccess: (data: DigestStatus) => {
    client.setQueryData(queryKey, data);
    void client.invalidateQueries({ queryKey: historyKey });
  },
});

export const useSaveDigest = () =>
  useMutation(options(useQueryClient(), async (body: Schema['DigestSettings']) => (await adminApi.PUT(path, { body })).data!));
export const useTestDigest = () =>
  useMutation(options(useQueryClient(), async (body: Schema['DigestTest']) => (await adminApi.POST(`${path}/test`, { body })).data!));
export const usePublishDigest = () =>
  useMutation(options(useQueryClient(), async (body: Schema['DigestPublish']) => (await adminApi.POST(`${path}/publish`, { body })).data!));
export const useUpdateDigest = () =>
  useMutation(options(useQueryClient(), async (body: Schema['DigestUpdate']) => (await adminApi.POST(`${path}/update`, { body })).data!));
