import { createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { GroupedItem, ListView, Status } from './model';

const KEY = ['diary'] as const;
const PAGE_SIZE = 20;

/** Вид списка, который помнит API: бот и сайт открывают дневник в том виде, в каком его оставили. */
export function useListView() {
  return useQuery({
    queryKey: [...KEY, 'list-view'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/list-view')).data!,
    staleTime: Infinity,
  });
}

/** Запоминает вид сразу в кеше, не дожидаясь ответа: переключение вкладки не мигает. */
export function useSaveListView() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (view: ListView) => (await createSiteClient().PUT('/v1/me/diary/list-view', { body: view })).data!,
    onMutate: (view) => queryClient.setQueryData([...KEY, 'list-view'], view),
    onError: () => queryClient.invalidateQueries({ queryKey: [...KEY, 'list-view'] }),
  });
}

/** Счётчики вкладок (по строкам списка с франшизами) и остаток лимита тарифа — всё из API. */
export function useSummary() {
  return useQuery({
    queryKey: [...KEY, 'summary'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/summary')).data!,
  });
}

export function useFacets(status: Status | null, genreId: number | null) {
  return useQuery({
    queryKey: [...KEY, 'facets', status, genreId],
    queryFn: async () =>
      (await createSiteClient().GET('/v1/me/diary/facets', { params: { query: { status: status ?? undefined, genre_id: genreId ?? undefined } } })).data!,
    placeholderData: keepPreviousData,
  });
}

/**
 * Страницы списка; следующая страница — по курсору из ответа. С группировкой это `/groups` (франшиза — одна строка),
 * без неё — плоский `/entries`, приведённый к тому же виду строк.
 */
export function useRows(view: ListView, grouped: boolean) {
  return useInfiniteQuery({
    queryKey: [...KEY, grouped ? 'groups' : 'entries', view],
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam }): Promise<{ items: GroupedItem[]; next_cursor?: string | null }> => {
      const query = { status: view.status ?? undefined, sort: view.sort, genre_id: view.genre_id ?? undefined, rating: view.rating ?? undefined, cursor: pageParam, limit: PAGE_SIZE };
      if (grouped) return (await createSiteClient().GET('/v1/me/diary/groups', { params: { query } })).data!;
      const page = (await createSiteClient().GET('/v1/me/diary/entries', { params: { query } })).data!;
      return { items: page.items.map((entry) => ({ entry })), next_cursor: page.next_cursor };
    },
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    placeholderData: keepPreviousData,
  });
}

/** Последняя запись «Смотрю»: из неё делается блок «Продолжить». */
export function useContinue() {
  return useQuery({
    queryKey: [...KEY, 'continue'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/entries', { params: { query: { status: 'watching', sort: 'recent', limit: 1 } } })).data!.items[0] ?? null,
  });
}

/** Настройки дневника; сайту нужна «по франшизам». Остальные поля при сохранении уходят как есть. */
export function useDiarySettings() {
  return useQuery({
    queryKey: [...KEY, 'settings'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/settings')).data!,
  });
}

export function useSaveGrouping() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (group: boolean) => {
      const current = (await createSiteClient().GET('/v1/me/diary/settings')).data!;
      return (await createSiteClient().PUT('/v1/me/diary/settings', { body: { ...current, group_franchises: group } })).data!;
    },
    onSuccess: (settings) => {
      queryClient.setQueryData([...KEY, 'settings'], settings);
      return queryClient.invalidateQueries({ queryKey: [...KEY, 'groups'] });
    },
  });
}

/** Изменение записи: абсолютные значения; после него список, счётчики и жанры берутся заново. */
export function usePatchEntry() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({ titleId, body }: { titleId: number; body: { progress?: number; status?: Status } }) =>
      (await createSiteClient().PATCH('/v1/me/diary/entries/{title_id}', { params: { path: { title_id: titleId } }, body })).data!,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: KEY }),
  });
}
