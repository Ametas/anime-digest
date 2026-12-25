import { type components, createSiteClient } from '@anime-hub/api/site';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import type { Media } from '../media/model';

export type ImportJob = components['schemas']['ImportJob'];

const KEY = ['import'] as const;
const ACTIVE = [...KEY, 'active'] as const;
/** Как часто спрашиваем о ходе импорта, пока он идёт. В скрытой вкладке запросов нет. */
const POLL_MS = 2_000;

export const isFinished = (job: ImportJob) => job.status === 'done' || job.status === 'failed';

type Start = { kind: 'nick'; source: string; username: string; media: Media } | { kind: 'file'; file: File };

/**
 * Импорт списка: одна задача на человека, работу делает сервер. Если импорт уже идёт (запустили в боте или шторку закрыли), показываем его.
 * Законченный остаётся на экране, пока не нажмут «Перенести ещё».
 */
export function useImport() {
  const client = useQueryClient();
  const [id, setId] = useState<string | null>(null);
  const active = useQuery({
    queryKey: ACTIVE,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/imports/active', { signal })).data!.job ?? null,
  });
  if (id === null && active.data) setId(active.data.id);
  const job = useQuery({
    queryKey: [...KEY, 'job', id],
    enabled: id !== null,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/imports/{id}', { signal, params: { path: { id: id! } } })).data!,
    refetchInterval: (q) => (q.state.data && isFinished(q.state.data) ? false : POLL_MS),
  });
  const done = job.data?.status === 'done';
  // список переехал: дневник, счётчики и метки «в дневнике» в поиске устарели
  useEffect(() => {
    if (!done) return;
    void client.invalidateQueries({ queryKey: ['diary'], predicate: (q) => !['settings', 'list-view'].includes(String(q.queryKey[1])) });
    void client.invalidateQueries({ queryKey: ['search'], predicate: (q) => q.queryKey[1] !== 'sources' });
  }, [client, done]);
  const start = useMutation({
    mutationFn: async (req: Start) => {
      const api = createSiteClient();
      if (req.kind === 'nick') return (await api.POST('/v1/me/diary/imports', { body: { source: req.source, username: req.username, media: req.media } })).data!;
      return (await api.POST('/v1/me/diary/imports/file', {
        params: { query: { name: req.file.name } },
        // тип OpenAPI описывает тело как список байтов; на самом деле уходит сам файл как есть
        body: req.file as unknown as number[],
        bodySerializer: (body) => body as unknown as BodyInit,
        headers: { 'Content-Type': 'application/octet-stream' },
      })).data!;
    },
    onSuccess: (created) => {
      client.setQueryData([...KEY, 'job', created.id], created);
      setId(created.id);
    },
    // «импорт уже идёт»: показываем его
    onError: () => client.invalidateQueries({ queryKey: ACTIVE }),
  });
  const reset = () => {
    client.setQueryData(ACTIVE, null);
    start.reset();
    setId(null);
  };
  return { job: id === null ? null : (job.data ?? null), pending: active.isPending || (id !== null && job.isPending), start, reset };
}
