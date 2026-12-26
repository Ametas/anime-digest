import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

const KEY = ['admin', 'tags'] as const;

export class TagsError extends Error {
  constructor(public status: number, message: string) { super(message); }
}

async function ok<T>(res: { data?: T; error?: unknown; response: Response }): Promise<T> {
  if (res.data !== undefined) return res.data;
  throw new TagsError(res.response.status, (res.error as { detail?: string } | undefined)?.detail ?? String(res.response.status));
}

/** Состояние разметки: версия словаря, модели, суточный остаток, названия тегов. */
export function useTagsOverview() {
  return useQuery({ queryKey: [...KEY, 'overview'], queryFn: async () => (await adminApi.GET('/v1/admin/tags')).data! });
}

/** Прогоны; пока хоть один идёт, обновляем список каждые две секунды. */
export function useTagRuns() {
  return useQuery({
    queryKey: [...KEY, 'runs'],
    queryFn: async () => (await adminApi.GET('/v1/admin/tags/runs')).data!,
    refetchInterval: (q) => (q.state.data?.some((r) => r.status === 'running') ? 2000 : false),
  });
}

export function useStartRun() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: { model: string; effort: string | null; diary: number; random: number }) => ok(await adminApi.POST('/v1/admin/tags/runs', { body })),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: [...KEY, 'runs'] });
      void qc.invalidateQueries({ queryKey: [...KEY, 'overview'] });
    },
  });
}

/** Раздел, словарь и пилотная выборка пакетной разметки; без них — аниме, действующий словарь и весь каталог. */
export type BatchScope = { media: 'anime' | 'manga'; vocab: 'v2' | 'v3'; sampleHeads: number | null };

/** Поля запроса про раздел, словарь и выборку: у значений по умолчанию их нет. */
function scopeFields(scope: BatchScope) {
  return {
    ...(scope.media === 'manga' ? { media: scope.media } : {}),
    ...(scope.vocab === 'v3' ? { vocab_version: scope.vocab } : {}),
    ...(scope.sampleHeads ? { sample_heads: scope.sampleHeads } : {}),
  };
}

/** Предпросмотр боевой разметки пакетом: сколько тайтлов уйдёт и примерная цена. Запрашиваем по кнопке, а не на каждый символ в поле. */
export function useBatchPreview(model: string, limit: number | null, scope: BatchScope, enabled: boolean) {
  return useQuery({
    queryKey: [...KEY, 'batch-preview', model, limit, scope],
    enabled: enabled && model !== '',
    retry: false,
    queryFn: async () => ok(await adminApi.GET('/v1/admin/tags/batch/preview', { params: { query: { model, ...(limit ? { limit } : {}), ...scopeFields(scope) } } })),
  });
}

export function useStartBatch() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ scope, ...body }: { model: string; effort: string | null; limit: number | null; scope: BatchScope }) =>
      ok(await adminApi.POST('/v1/admin/tags/batch', { body: { ...body, ...scopeFields(scope) } })),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: [...KEY, 'runs'] });
      void qc.invalidateQueries({ queryKey: [...KEY, 'batch-preview'] });
    },
  });
}

/** Следующий непроверенный тайтл прогона (по одному за раз): после сохранения подтягивается следующий. */
export function useNextToReview(runId: number | null) {
  return useQuery({
    queryKey: [...KEY, 'review', runId],
    enabled: runId !== null,
    queryFn: async () => (await adminApi.GET('/v1/admin/tags/runs/{id}/titles', { params: { path: { id: runId! }, query: { unreviewed: true, limit: 1 } } })).data!,
  });
}

export function useSaveReview(runId: number) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ titleId, wrong, missing }: { titleId: number; wrong: string[]; missing: string | null }) =>
      ok(await adminApi.PUT('/v1/admin/tags/runs/{id}/titles/{title_id}/review', { params: { path: { id: runId, title_id: titleId } }, body: { wrong, missing } })),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: [...KEY, 'review', runId] });
      void qc.invalidateQueries({ queryKey: [...KEY, 'metrics', runId] });
    },
  });
}

export function useRunMetrics(runId: number | null, compare: number | null) {
  return useQuery({
    queryKey: [...KEY, 'metrics', runId, compare],
    enabled: runId !== null,
    queryFn: async () => (await adminApi.GET('/v1/admin/tags/runs/{id}/metrics', { params: { path: { id: runId! }, query: compare ? { compare } : {} } })).data!,
  });
}

/** Ручной пилот без API поставщика: инструкция для чата, порция карточек и внесение ответа модели. Всегда словарь v3 (кандидат). */
export function useManualInstructions() {
  return useMutation({ mutationFn: async () => ok(await adminApi.GET('/v1/admin/tags/manual/instructions', { params: { query: { vocab_version: 'v3' } } })) });
}

export function useManualNext() {
  return useMutation({
    mutationFn: async (v: { sampleHeads: number; limit: number }) =>
      ok(await adminApi.GET('/v1/admin/tags/manual/next', { params: { query: { vocab_version: 'v3', sample_heads: v.sampleHeads, limit: v.limit } } })),
  });
}

export function useManualImport() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (v: { text: string; label: string }) =>
      ok(await adminApi.POST('/v1/admin/tags/manual/import', { body: { vocab_version: 'v3', text: v.text, ...(v.label.trim() ? { label: v.label.trim() } : {}) } })),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: [...KEY, 'runs'] });
    },
  });
}
