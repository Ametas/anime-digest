import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

export interface Appearance { holiday: string; season: string; fx: boolean }

const KEY = ['admin', 'appearance'] as const;

/** Что админ выбрал сейчас: праздник, сезон и разрешены ли эффекты. */
export function useAppearance() {
  return useQuery({ queryKey: KEY, queryFn: async () => (await adminApi.GET('/v1/admin/site/appearance')).data! });
}

/** Заменяет все три значения целиком (повтор безопасен) и пишет в аудит. */
export function useSaveAppearance() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: Appearance) => (await adminApi.PUT('/v1/admin/site/appearance', { body })).data!,
    onSuccess: (data) => qc.setQueryData(KEY, data),
  });
}
