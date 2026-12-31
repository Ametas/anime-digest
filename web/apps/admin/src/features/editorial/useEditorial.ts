import type { components } from '@anime-hub/api/admin';
import { useIsMutating, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { states } from './states';
import { adminApi } from '../../api';

type Schema = components['schemas'];
export type EditorialSettings = Schema['EditorialSettings'];
export type EditorialPost = Schema['EditorialPost'];
export type EditorialStatus = Schema['EditorialStatus'];
export type Rubric = Schema['EditorialRubric'];
export type Channel = Schema['EditorialChannel'];
type EditorialGenerate = Schema['EditorialGenerate'];
export type EditorialNote = Schema['EditorialNote'];
export type EditorialTopic = Schema['EditorialTopic'];
export type EditorialTopics = Schema['EditorialTopics'];
export type EditorialSearch = Schema['EditorialSearch'];

/** Рубрика канала манги устроена как одноимённая у аниме: правила экрана у них общие. */
export const twin = (rubric: string) => rubric.replace(/^manga_/, '');

export const EDITORIAL_PROMPT_LIMIT = 1200;
const key = ['admin', 'editorial'] as const;
export const editorialKey = key;
/** Неделя канала: дни, время и модели рубрик видны и в ней. */
export const scheduleKey = [...key, 'schedule'] as const;
/** Что помнят маскоты: меняется с каждым постом. */
export const memoryKey = [...key, 'memory'] as const;
const rubricKey = (rubric: Rubric) => [...key, rubric] as const;
const params = (rubric: Rubric) => ({ query: { rubric } });

/** Как часто перечитывать: пока пишет модель, видно, сколько ждём; `false` — ничего не происходит. */
function pace(posts: EditorialPost[] = []) {
  if (posts.some((p) => p.state === 'preparing')) return 2000;
  if (posts.some((p) => p.removal === 'asked' || states[p.state]?.poll === 'processing')) return 5000;
  return posts.some((p) => states[p.state]?.poll === 'moderation') ? 30_000 : false;
}

export function useEditorial(rubric: Rubric, enabled = true) {
  return useQuery({
    enabled,
    queryKey: rubricKey(rubric),
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/editorial', { signal, params: params(rubric) })).data!,
    refetchInterval: ({ state }) => {
      const current = state.data;
      return pace(current?.posts) || (current && current.settings.mode !== 'manual' ? 300_000 : false);
    },
  });
}

export const historyKey = [...key, 'history'] as const;

/** История всего канала вместе с утренним дайджестом. Грузится, только когда её открыли. */
export function useWholeHistory(enabled: boolean) {
  return useQuery({
    queryKey: historyKey,
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/editorial/history', { signal })).data!,
    enabled,
    refetchInterval: ({ state }) => pace(state.data),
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
    void client.invalidateQueries({ queryKey: historyKey });
    void client.invalidateQueries({ queryKey: scheduleKey });
    void client.invalidateQueries({ queryKey: memoryKey });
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

/** Действие с версией. Если её уже забрали в отправку, показываем свежее состояние. */
function useVersion(rubric: Rubric, path: '/v1/admin/editorial/withdraw' | '/v1/admin/editorial/publish') {
  const client = useQueryClient();
  return useMutation({
    ...mutation,
    mutationFn: async ({ id, revision }: Pick<EditorialPost, 'id' | 'revision'>) =>
      (await adminApi.POST(path, { body: { id, revision }, params: params(rubric) })).data!,
    onSuccess: useUpdate(),
    onError: () => Promise.all([rubricKey(rubric), historyKey].map((queryKey) => client.invalidateQueries({ queryKey, exact: true }))),
  });
}

/** Убирает версию из очереди. */
export const useWithdraw = (rubric: Rubric) => useVersion(rubric, '/v1/admin/editorial/withdraw');

/** Просит бота удалить пост из канала. */
export function useRemove(rubric: Rubric) {
  return useMutation({
    ...mutation,
    mutationFn: async (id: number) =>
      (await adminApi.POST('/v1/admin/editorial/remove', { body: { message_id: id }, params: params(rubric) })).data!,
    onSuccess: useUpdate(),
  });
}

/** Публикует ожидающую версию сразу. */
export const usePublish = (rubric: Rubric) => useVersion(rubric, '/v1/admin/editorial/publish');

const topicsKey = (rubric: Rubric) => [...key, 'topics', rubric] as const;

export const searching = (s?: EditorialSearch | null) => s?.state === 'queued' || s?.state === 'running';

/** Запас тем рубрики и ход поиска: пока он идёт, перечитываем часто. */
export function useTopics(rubric: Rubric) {
  return useQuery({
    queryKey: topicsKey(rubric),
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/editorial/topics', { signal, params: params(rubric) })).data!,
    refetchInterval: ({ state }) => (searching(state.data?.search) ? 2000 : false),
  });
}

function useTopicsUpdate(rubric: Rubric) {
  const client = useQueryClient();
  const queryKey = topicsKey(rubric);
  return async (data: EditorialTopics) => {
    await client.cancelQueries({ queryKey });
    client.setQueryData(queryKey, data);
    // сколько тем ждёт решения, видно в неделе, в списке рубрик и в меню
    void client.invalidateQueries({ queryKey: scheduleKey });
  };
}

export function useMoreTopics(rubric: Rubric) {
  return useMutation({
    ...mutation,
    mutationFn: async () => (await adminApi.POST('/v1/admin/editorial/topics', { params: params(rubric) })).data!,
    onSuccess: useTopicsUpdate(rubric),
  });
}

export function useDecideTopic(rubric: Rubric) {
  return useMutation({
    ...mutation,
    mutationFn: async ({ id, approve }: { id: number; approve: boolean }) =>
      (await adminApi.PUT('/v1/admin/editorial/topics/{id}', { params: { path: { id }, ...params(rubric) }, body: { approve } })).data!,
    onSuccess: useTopicsUpdate(rubric),
  });
}
