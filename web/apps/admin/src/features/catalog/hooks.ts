import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

/** Здоровье источников: включён ли, состояние предохранителя, последняя ошибка. */
export function useProviders() {
  return useQuery({
    queryKey: ['admin', 'providers'],
    queryFn: async () => (await adminApi.GET('/v1/admin/catalog/providers')).data!,
    refetchInterval: 30_000,
  });
}

/** Открытые случаи карантина: тайтлы, которые источник отдал спорно и которые ждут решения. */
export function useQuarantine() {
  return useQuery({
    queryKey: ['admin', 'quarantine'],
    queryFn: async () => (await adminApi.GET('/v1/admin/catalog/quarantine', { params: { query: { status: 'open', limit: 50 } } })).data!,
  });
}

export function useIgnoreQuarantine() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => adminApi.POST('/v1/admin/catalog/quarantine/{id}/ignore', { params: { path: { id } } }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['admin', 'quarantine'] }),
  });
}
