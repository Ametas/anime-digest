import { createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { ListView, Status } from './model';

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

/** Страницы списка по франшизам; следующая страница — по курсору из ответа. */
export function useGroups(view: ListView) {
  return useInfiniteQuery({
    queryKey: [...KEY, 'groups', view],
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam }) =>
      (
        await createSiteClient().GET('/v1/me/diary/groups', {
          params: { query: { status: view.status ?? undefined, sort: view.sort, genre_id: view.genre_id ?? undefined, rating: view.rating ?? undefined, cursor: pageParam, limit: PAGE_SIZE } },
        })
      ).data!,
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    placeholderData: keepPreviousData,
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
