import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';
import type { components } from '@anime-hub/api/admin';

/** Маскот, чьим голосом отвечает ИИ-подбор (общий список маскотов сервиса). */
export type Persona = components['schemas']['Mascot'];

const KEY = ['admin', 'arena'] as const;

/** Хватает ли моделей и сколько ходов осталось на сегодня. */
export function useArenaStatus() {
  return useQuery({
    queryKey: [...KEY, 'status'],
    queryFn: async () => (await adminApi.GET('/v1/admin/arena')).data!,
  });
}

export function useBattles() {
  return useQuery({
    queryKey: [...KEY, 'battles'],
    queryFn: async () => (await adminApi.GET('/v1/admin/arena/battles')).data!,
  });
}

export function useBattle(id: number | null) {
  return useQuery({
    queryKey: [...KEY, 'battle', id],
    enabled: id !== null,
    queryFn: async () => (await adminApi.GET('/v1/admin/arena/battles/{id}', { params: { path: { id: id! } } })).data!,
  });
}

export function useArenaStats() {
  return useQuery({
    queryKey: [...KEY, 'stats'],
    queryFn: async () => (await adminApi.GET('/v1/admin/arena/stats')).data!,
  });
}

/** После любого хода или оценки обновляем состояние, список и сводку; сам диалог кладём в кеш из ответа. */
function useRefresh() {
  const qc = useQueryClient();
  return (battleId?: number, data?: unknown) => {
    if (battleId !== undefined && data) qc.setQueryData([...KEY, 'battle', battleId], data);
    void qc.invalidateQueries({ queryKey: [...KEY, 'status'] });
    void qc.invalidateQueries({ queryKey: [...KEY, 'battles'] });
    void qc.invalidateQueries({ queryKey: [...KEY, 'stats'] });
  };
}

/** Ошибка API с текстом `detail` для показа. */
export class ArenaError extends Error {
  constructor(public status: number, message: string) { super(message); }
}

async function ok<T>(res: { data?: T; error?: unknown; response: Response }): Promise<T> {
  if (res.data !== undefined) return res.data;
  const detail = (res.error as { detail?: string } | undefined)?.detail;
  throw new ArenaError(res.response.status, detail ?? String(res.response.status));
}

export function useStartBattle() {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ text, persona, models }: { text: string; persona: Persona; models: string[] }) => ok(await adminApi.POST('/v1/admin/arena/battles', { body: { text, persona, models } })),
    onSuccess: (data) => refresh(data.id, data),
  });
}

export function useBattleTurn(id: number) {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (text: string) => ok(await adminApi.POST('/v1/admin/arena/battles/{id}/turns', { params: { path: { id } }, body: { text } })),
    onSuccess: (data) => refresh(id, data),
  });
}

export function useBattleVote(id: number) {
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async (vote: 'a' | 'b' | 'tie' | 'bad' | 'good') => ok(await adminApi.POST('/v1/admin/arena/battles/{id}/vote', { params: { path: { id } }, body: { vote } })),
    onSuccess: (data) => refresh(id, data),
  });
}

/** Настройки арены: усилие Claude по моделям. */
export function useArenaSettings() {
  return useQuery({
    queryKey: [...KEY, 'settings'],
    queryFn: async () => (await adminApi.GET('/v1/admin/arena/settings')).data!,
  });
}

/** Задаёт усилие модели (`null` — умолчание). Действует на новые диалоги; ответ — обновлённые настройки. */
export function useSetEffort() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ model, effort }: { model: string; effort: string | null }) => ok(await adminApi.PUT('/v1/admin/arena/settings', { body: { model, effort } })),
    onSuccess: (data) => qc.setQueryData([...KEY, 'settings'], data),
  });
}

/** Модель, которая проверяет вопросы в чате сайта; `null` выключает проверку. Ответ — обновлённые настройки. */
export function useSetSiteGuard() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (model: string | null) => ok(await adminApi.PUT('/v1/admin/arena/site-guard', { body: { model } })),
    onSuccess: (data) => qc.setQueryData([...KEY, 'settings'], data),
  });
}

/** Модель ИИ-подбора на сайте: одна на всех пользователей. Ответ — обновлённые настройки. */
export function useSetSiteModel() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (model: string) => ok(await adminApi.PUT('/v1/admin/arena/site-model', { body: { model } })),
    onSuccess: (data) => qc.setQueryData([...KEY, 'settings'], data),
  });
}
