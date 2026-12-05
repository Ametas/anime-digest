import { ApiError } from '@anime-hub/api/admin';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

const key = (telegramId: number) => ['admin', 'user', telegramId] as const;

/** Карточка пользователя по Telegram id. `404` — это «нет такого», а не сбой: отдаём `null`. */
export function useUser(telegramId: number | null) {
  return useQuery({
    queryKey: key(telegramId ?? 0),
    enabled: telegramId !== null,
    retry: false,
    queryFn: async () => {
      try {
        return (await adminApi.GET('/v1/admin/users/{telegram_id}', { params: { path: { telegram_id: telegramId! } } })).data!;
      } catch (e) {
        if (e instanceof ApiError && e.status === 404) return null;
        throw e;
      }
    },
  });
}

/** Выдать подписку; причина обязательна и попадает в аудит. */
export function useGrant(telegramId: number) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (body: { plan_code: string; days: number; reason: string }) =>
      adminApi.POST('/v1/admin/users/{telegram_id}/subscriptions', { params: { path: { telegram_id: telegramId } }, body }),
    onSuccess: () => qc.invalidateQueries({ queryKey: key(telegramId) }),
  });
}

/** Отозвать подписку. Подписка Stars в Telegram отменяется отдельно: ответ говорит, нужно ли это. */
export function useRevoke(telegramId: number) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (id: number) => (await adminApi.DELETE('/v1/admin/subscriptions/{id}', { params: { path: { id } } })).data!,
    onSuccess: () => qc.invalidateQueries({ queryKey: key(telegramId) }),
  });
}

/** Блокировка и разблокировка: причина обязательна. После неё обновляются и карточка, и списки (чипы со счётчиками). */
export function useBlock(telegramId: number) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ block, reason }: { block: boolean; reason: string }) =>
      (await adminApi.POST(block ? '/v1/admin/users/{telegram_id}/block' : '/v1/admin/users/{telegram_id}/unblock', { params: { path: { telegram_id: telegramId } }, body: { reason } })).data!,
    onSuccess: () => Promise.all([qc.invalidateQueries({ queryKey: key(telegramId) }), qc.invalidateQueries({ queryKey: ['admin', 'users', 'list'] })]),
  });
}
