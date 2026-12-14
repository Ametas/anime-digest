import type { components } from '@anime-hub/api/admin';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

export function useAchievements(telegramId: number, year?: number) {
  const client = useQueryClient();
  const queryKey = ['admin', 'user', telegramId, 'achievements', year ?? 'all'];
  const path = { telegram_id: telegramId };
  const query = year ? { year } : {};
  const awards = useQuery({
    queryKey,
    queryFn: async () => (await adminApi.GET('/v1/admin/users/{telegram_id}/achievements', { params: { path, query } })).data!,
  });
  const change = useMutation({
    mutationFn: async ({ code, body }: { code: string; body: components['schemas']['SetAchievement'] }) =>
      adminApi.PUT('/v1/admin/users/{telegram_id}/achievements/{code}', { params: { path: { ...path, code }, query }, body }),
    onSuccess: () => client.invalidateQueries({ queryKey }),
  });
  return { awards, change };
}
