import type { components } from '@anime-hub/api/admin';
import { type QueryClient, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

/** Здоровье источников: включён ли, состояние предохранителя, последняя ошибка. */
export function useProviders() {
  return useQuery({
    queryKey: ['admin', 'providers'],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/catalog/providers', { signal })).data!,
    refetchInterval: 30_000,
  });
}

/** Открытые случаи карантина: тайтлы, которые источник отдал спорно и которые ждут решения. */
export function useQuarantine() {
  return useQuery({
    queryKey: ['admin', 'quarantine'],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/catalog/quarantine', { signal, params: { query: { status: 'open', limit: 50 } } })).data!,
  });
}

export function useIgnoreQuarantine() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => adminApi.POST('/v1/admin/catalog/quarantine/{id}/ignore', { params: { path: { id } } }),
    onSuccess: () => settled(qc),
  });
}

/** Случай решён: обновляем список и число открытых в меню. */
const settled = (qc: QueryClient) => Promise.all([qc.invalidateQueries({ queryKey: ['admin', 'quarantine'] }), qc.invalidateQueries({ queryKey: ['admin', 'overview'] })]);

/** «Это он»: закрепляет запись источника за тайтлом каталога. Подходящий случай карантина API закрывает сам. */
export function usePin() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (body: { title_id: number; provider: string; external_id: string }) => adminApi.POST('/v1/admin/catalog/pins', { body: { ...body, note: null } }),
    onSuccess: () => settled(qc),
  });
}

/** Включает или выключает источник (сильнее `.env`); `null` снимает переключатель и возвращает значение из `.env`. Ответ — обновлённое здоровье всех источников. */
export function useSwitchProvider() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ code, enabled }: { code: string; enabled: boolean | null }) => (await adminApi.PUT('/v1/admin/catalog/providers/{code}', { params: { path: { code } }, body: { enabled } })).data!,
    onSuccess: (data) => qc.setQueryData(['admin', 'providers'], data),
  });
}

/** Охват франшиз среди видимых тайтлов: от него зависят «Продолжения» и приквелы в рекомендациях. */
export function useFranchiseCoverage() {
  return useQuery({
    queryKey: ['admin', 'franchise-coverage'],
    queryFn: async () => (await adminApi.GET('/v1/admin/catalog/franchise-coverage')).data!,
    staleTime: 60_000,
  });
}

/** Функции, которые переключаются из админки (замена флагов `.env`), и их состояние. */
export function useFeatures() {
  return useQuery({
    queryKey: ['admin', 'features'],
    queryFn: async () => (await adminApi.GET('/v1/admin/features')).data!,
  });
}

/** Включает или выключает функцию; `null` возвращает значение из `.env`. Ответ — обновлённый список функций. */
export function useSwitchFeature() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async ({ key, enabled }: { key: string; enabled: boolean | null }) => (await adminApi.PUT('/v1/admin/features/{key}', { params: { path: { key } }, body: { enabled } })).data!,
    onSuccess: (data) => qc.setQueryData(['admin', 'features'], data),
  });
}

const vibixKey = ['admin', 'catalog', 'vibix'] as const;

export function useVibixSettings() {
  return useQuery({
    queryKey: vibixKey,
    queryFn: async () => (await adminApi.GET('/v1/admin/catalog/vibix')).data!,
  });
}

export function useSaveVibixSettings() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: components['schemas']['VibixSettings']) =>
      (await adminApi.PUT('/v1/admin/catalog/vibix', { body })).data!,
    onSuccess: (data) => qc.setQueryData(vibixKey, data),
  });
}
