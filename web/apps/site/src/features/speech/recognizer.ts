import { ApiError, createSiteClient, type components } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';
import { mode } from './preference';
import { CaptureError, supportsCapture } from './capture';

export type SpeechStatus = Pick<components['schemas']['SpeechStatus'], 'languages' | 'sample_rate_hz' | 'max_seconds'>;

export interface SpeechRecognizer {
  transcribe: (pcm: ArrayBuffer, lang: string, signal: AbortSignal) => Promise<string>;
}

export function useSpeechStatus(enabled: boolean) {
  return useQuery({
    queryKey: ['speech', 'status'],
    enabled: enabled && supportsCapture(),
    retry: false,
    staleTime: 60_000,
    refetchOnWindowFocus: false,
    queryFn: async ({ signal }) => {
      const { data } = await createSiteClient().GET('/v1/me/speech', { signal }).catch((error: unknown) => {
        // Выключенная функция — штатный ответ, кешируем и его между открытиями карточек.
        if (error instanceof ApiError && error.status === 404) return { data: null };
        throw error;
      });
      if (!data || !data.languages.length || data.sample_rate_hz !== 16_000 || data.max_seconds < 1 || data.max_seconds > 30) return null;
      return data;
    },
  });
}

// Аудио и текст не должны попасть в кеш запросов или очередь повторов.
export const serverRecognizer: SpeechRecognizer = {
  async transcribe(pcm, lang, signal) {
    signal.throwIfAborted();
    // В другой вкладке режим уже мог измениться до доставки события storage.
    if (mode() !== 'server') throw Error();
    const { data } = await createSiteClient().POST('/v1/me/speech', {
      params: { query: { lang } },
      // Как при поиске по кадру, OpenAPI описывает поток байтов как number[].
      body: pcm as unknown as number[],
      bodySerializer: () => pcm,
      headers: { 'Content-Type': 'application/octet-stream' },
      signal,
      redirect: 'error',
      cache: 'no-store',
    });
    return data!.text.trim();
  },
};

export function speechError(error: unknown) {
  if (error instanceof CaptureError) return error.reason;
  if (error instanceof ApiError) {
    if (error.status === 401) return 'session';
    if (error.status === 429) return 'busy';
    if (error.status === 413) return 'long';
  }
  return 'unavailable';
}
