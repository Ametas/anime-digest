import { createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { type Media, mediaQuery } from '../media';
import { askMascot } from './askMascot';
import { type AiAsk, type AiStatus, type Filters, MAX_OFFSET, PAGE, toQuery } from './model';

const KEY = ['recommendations'] as const;

/**
 * Значения фильтров. Пока функция выключена, API отвечает `404`: запрос не повторяется, а `isError` служит признаком «рекомендаций нет»
 * (пункта в меню нет, страница говорит об этом).
 */
export function useRecFacets(media: Media = 'anime') {
  return useQuery({
    queryKey: [...KEY, 'facets', media],
    retry: false,
    staleTime: 10 * 60_000,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations/facets', { params: { query: { media: mediaQuery(media) } }, signal });
      if (!data) throw error ?? new Error('facets');
      return data;
    },
  });
}

/** Что подбор знает о вкусе пользователя (для блока «Что я знаю о вашем вкусе»); недоступность не мешает странице. */
export function useRecTaste() {
  return useQuery({
    queryKey: [...KEY, 'taste'],
    retry: false,
    staleTime: 5 * 60_000,
    queryFn: async () => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations/taste');
      if (!data) throw error ?? new Error('taste');
      return data;
    },
  });
}

/** Выгрузка данных вкуса (JSON строкой) для сверки подбора вне сервера; запрашивается по кнопке. */
export function useTasteExport() {
  return useMutation({
    mutationFn: async () => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations/taste/export');
      if (!data) throw error ?? new Error('taste export');
      return JSON.stringify(data);
    },
  });
}

/** Подбор по страницам; при смене фильтров прежний список остаётся на экране, пока грузится новый. */
export function useRecommendations(media: Media, filters: Filters, side: boolean, enabled: boolean) {
  const query = { ...toQuery(filters, side), media: mediaQuery(media) };
  return useInfiniteQuery({
    queryKey: [...KEY, 'list', query],
    enabled,
    retry: false,
    staleTime: 60_000,
    placeholderData: keepPreviousData,
    initialPageParam: 0,
    queryFn: async ({ pageParam, signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations', { params: { query: { ...query, limit: PAGE, offset: pageParam } }, signal });
      if (!data) throw error ?? new Error('recommendations');
      return data;
    },
    getNextPageParam: (last) => {
      const next = last.offset + last.items.length;
      return last.items.length === PAGE && next < last.pool && next <= MAX_OFFSET ? next : undefined;
    },
  });
}

/** Сколько советов показывает «Для вас» на главной; следующий за ними — запасной для «Вашего вечера». */
export const FOR_YOU = 3;

/** Лучшие советы подбора для главной; функция выключена — `404`, советов просто нет. */
export function useTopPicks() {
  return useQuery({
    queryKey: [...KEY, 'top'],
    retry: false,
    staleTime: 10 * 60_000,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations', { params: { query: { limit: FOR_YOU + 1, offset: 0 } }, signal });
      if (!data) throw error ?? new Error('top picks');
      return data.items;
    },
  });
}

/** Скрытое из подбора раздела («Не интересно»); недоступность не мешает странице. */
export function useDismissed(media: Media) {
  return useQuery({
    queryKey: [...KEY, 'dismissed', media],
    retry: false,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations/dismissed', { params: { query: { media: mediaQuery(media) } }, signal });
      if (!data) throw error ?? new Error('dismissed');
      return data;
    },
  });
}

/** «Не интересно»: скрыть тайтл и его франшизу. Выдачу не перезапрашиваем: карточка сама сворачивается с кнопкой «Отменить». */
export function useDismiss() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (titleId: number) => {
      const { error } = await createSiteClient().PUT('/v1/me/recommendations/dismissed/{title_id}', { params: { path: { title_id: titleId } } });
      if (error) throw error;
    },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: [...KEY, 'dismissed'] }),
  });
}

/** Вернуть скрытое в подбор: обновляем и список скрытого, и выдачу (тайтл должен вернуться на своё место). */
export function useRestore() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (titleId: number) => {
      const { error } = await createSiteClient().DELETE('/v1/me/recommendations/dismissed/{title_id}', { params: { path: { title_id: titleId } } });
      if (error) throw error;
    },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: KEY, predicate: (q) => q.queryKey[1] === 'dismissed' || q.queryKey[1] === 'list' }),
  });
}

/** ИИ-маскот: доступен ли (тариф, подключённая модель), характеры и сколько вопросов осталось сегодня. */
export function useAiStatus() {
  return useQuery({
    queryKey: [...KEY, 'ai'],
    retry: false,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations/ai', { signal });
      if (!data) throw error ?? new Error('ai status');
      return data;
    },
  });
}

/** Вопрос маскоту. Вопросы идут одной очередью; остаток на сегодня берём из ответа, статус перезапрашиваем только после неудачи. */
export function useAiAsk() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationKey: [...KEY, 'ai', 'ask'],
    scope: { id: 'recommendations-ai' },
    mutationFn: (body: AiAsk) => askMascot(body),
    onSuccess: (reply) => queryClient.setQueryData<AiStatus>([...KEY, 'ai'], (s) => (s ? { ...s, remaining: reply.remaining } : s)),
    // вернулся ли ход, знает только сервер
    onError: () => queryClient.invalidateQueries({ queryKey: [...KEY, 'ai'], exact: true }),
  });
}
