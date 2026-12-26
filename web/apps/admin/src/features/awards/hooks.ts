import type { components } from '@anime-hub/api/admin';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

export type Rule = components['schemas']['RuleView'];
export type PutRule = components['schemas']['PutRule'];
export type Frame = components['schemas']['FrameView'];
export type Picked = components['schemas']['PickerItem'];

export type Media = components['schemas']['EditorialChannel'];

const KEY = ['admin', 'awards'] as const;

/** Правила секретных наград, включая выключенные. */
export function useRules() {
  return useQuery({ queryKey: [...KEY, 'rules'], queryFn: async () => (await adminApi.GET('/v1/admin/achievements/rules')).data! });
}

/** Пустые рамки всех редкостей: подложка предпросмотра иконки. Не меняются, грузятся один раз. */
export function useFrames() {
  return useQuery({
    queryKey: [...KEY, 'frames'],
    staleTime: Infinity,
    queryFn: async () => (await adminApi.GET('/v1/admin/achievements/frames')).data!,
  });
}

export function useSaveRule() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: async ({ code, body }: { code: string; body: PutRule }) => {
      const { data, error } = await adminApi.PUT('/v1/admin/achievements/rules/{code}', { params: { path: { code } }, body });
      if (!data) throw error ?? new Error('save');
      return data;
    },
    onSuccess: () => client.invalidateQueries({ queryKey: [...KEY, 'rules'] }),
  });
}

/** Загрузка иконки: тело — сам PNG 1024×1024 из редактора. */
export function useUploadIcon() {
  return useMutation({
    mutationFn: async (png: Blob) => {
      const { data, error } = await adminApi.PUT('/v1/admin/achievements/icons', {
        body: png as unknown as number[],
        bodySerializer: (body) => body as unknown as BodyInit,
        headers: { 'content-type': 'application/octet-stream' },
      });
      if (!data) throw error ?? new Error('upload');
      return data;
    },
  });
}

/** Поиск тайтлов каталога для правил; короче двух символов не ищем. */
export function useTitleSearch(q: string, media: Media = 'anime') {
  const text = q.trim();
  return useQuery({
    queryKey: [...KEY, 'titles', media, text],
    enabled: text.length >= 2,
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/achievements/titles', { params: { query: { q: text, media } }, signal })).data!,
    staleTime: 30_000,
  });
}
