import { createSiteClient } from '@anime-hub/api/site';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import type { IdentifyResponse } from './model';

const KEY = ['identify'] as const;

/**
 * Доступна ли функция и сколько поисков осталось сегодня. Пока функция выключена, API отвечает `404`: запрос не повторяется, `isSuccess` служит признаком
 * «пункт меню нужен».
 */
export function useIdentifyStatus() {
  return useQuery({
    queryKey: [...KEY, 'status'],
    retry: false,
    staleTime: 60_000,
    queryFn: async () => {
      const { data, error } = await createSiteClient().GET('/v1/me/identify');
      if (!data) throw error ?? new Error('identify');
      return data;
    },
  });
}

/** Поиск по кадру: тело запроса — сам файл. Квота и очередь у поискового сервиса считаются на сервере; успех обновляет остаток поисков. */
export function useIdentify() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: async ({ image, cropped }: { image: Blob; cropped: boolean }): Promise<IdentifyResponse> => {
      const { data } = await createSiteClient().POST('/v1/me/identify', {
        params: { query: { cropped } },
        // тип OpenAPI описывает тело как список байтов; на самом деле уходит сам файл как есть
        body: image as unknown as number[],
        bodySerializer: (body) => body as unknown as BodyInit,
        headers: { 'Content-Type': image.type || 'application/octet-stream' },
      });
      // ошибки ответа клиент превращает в `ApiError` сам
      return data!;
    },
    onSettled: () => client.invalidateQueries({ queryKey: [...KEY, 'status'] }),
  });
}

/** Вставка изображения из буфера обмена (скриншот) на всей странице. */
export function usePasteImage(onImage: (file: File) => void, enabled: boolean) {
  useEffect(() => {
    if (!enabled) return;
    const onPaste = (e: ClipboardEvent) => {
      const file = Array.from(e.clipboardData?.files ?? []).find((f) => f.type.startsWith('image/'));
      if (file) {
        e.preventDefault();
        onImage(file);
      }
    };
    document.addEventListener('paste', onPaste);
    return () => document.removeEventListener('paste', onPaste);
  }, [onImage, enabled]);
}
