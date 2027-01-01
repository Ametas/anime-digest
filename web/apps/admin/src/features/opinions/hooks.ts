import type { components } from '@anime-hub/api/admin';
import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi, ok } from '../../api';

type Schemas = components['schemas'];
export type Order = Schemas['StartOpinionRun'];
export type Item = Schemas['OpinionItem'];
export type Status = Schemas['OpinionStatus'];
export type Action = Schemas['OpinionAction'];
export type Mascot = Item['mascot'];

/** Что показать: состояние, а у черновиков ещё отдельно спорные. */
export type Filter = Status | 'flagged';

const KEY = ['admin', 'opinions'] as const;
const POLL_MS = 2000;

export function useOverview() {
  return useQuery({ queryKey: [...KEY, 'overview'], queryFn: async ({ signal }) => ok(await adminApi.GET('/v1/admin/opinions', { signal })) });
}

/** Оценка запуска: по кнопке, а не на каждый символ в поле. */
export function usePreview(order: Order | null) {
  return useQuery({
    queryKey: [...KEY, 'preview', order],
    enabled: order !== null,
    retry: false,
    gcTime: 0,
    queryFn: async ({ signal }) => ok(await adminApi.GET('/v1/admin/opinions/preview', { signal, params: { query: { ...order!, langs: order!.langs.join(',') } } })),
  });
}

/** Запуски; пока один идёт, вместе с ними обновляются счётчики и тексты. */
export function useRuns() {
  const qc = useQueryClient();
  return useQuery({
    queryKey: [...KEY, 'runs'],
    queryFn: async ({ signal }) => {
      const runs = await ok(await adminApi.GET('/v1/admin/opinions/runs', { signal }));
      const before = qc.getQueryData<Schemas['OpinionRun'][]>([...KEY, 'runs'])?.[0];
      if (before && before.done !== runs[0]?.done) {
        void qc.invalidateQueries({ queryKey: [...KEY, 'overview'] });
        void qc.invalidateQueries({ queryKey: [...KEY, 'texts'] });
      }
      return runs;
    },
    refetchInterval: (q) => (q.state.data?.some((r) => r.status === 'running') ? POLL_MS : false),
  });
}

/** После любого изменения экран перечитывает всё своё: счётчики, запуски и тексты связаны. */
function useChange<V>(change: (v: V) => Promise<unknown>) {
  const qc = useQueryClient();
  return useMutation({ mutationFn: change, onSuccess: () => qc.invalidateQueries({ queryKey: KEY }) });
}

export const useStart = () => useChange(async (body: Order) => ok(await adminApi.POST('/v1/admin/opinions/runs', { body })));

export const useStop = () => useChange(async (id: number) => ok(await adminApi.POST('/v1/admin/opinions/runs/{id}/stop', { params: { path: { id } } })));

export const useApproveClean = () => useChange(async () => ok(await adminApi.POST('/v1/admin/opinions/approve')));

export const useBulk = () => useChange(async (body: Schemas['OpinionBulk']) => ok(await adminApi.POST('/v1/admin/opinions/bulk', { body })));

export const useSaveText = ({ title_id, lang }: Item) =>
  useChange(async (body: Schemas['PutOpinion']) => ok(await adminApi.PUT('/v1/admin/opinions/texts/{title_id}/{lang}', { params: { path: { title_id, lang } }, body })));

export function useTexts(filter: Filter, limit: number) {
  const query = { limit, ...(filter === 'flagged' ? { status: 'draft' as const, flagged: true } : { status: filter }) };
  return useQuery({
    queryKey: [...KEY, 'texts', query],
    placeholderData: keepPreviousData,
    queryFn: async ({ signal }) => ok(await adminApi.GET('/v1/admin/opinions/texts', { signal, params: { query } })),
  });
}
