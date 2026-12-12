import type { components } from '@anime-hub/api/site';
import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, type QueryClient, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { DiarySettings, GroupedItem, ListView, Status } from './model';

const KEY = ['diary'] as const;

/** Что на экране зависит от записей: список, счётчики, «Продолжить», шторки. Настройки, вид списка и карточки каталога не перезапрашиваем. */
const ENTRY_DEPENDENT = ['groups', 'entries', 'summary', 'continue', 'entry', 'franchise', 'continuations'];

/**
 * После изменения записей перезапрашивается только зависимое от них (а не весь дневник): одно нажатие «±1 серия» не должно
 * плодить десяток запросов. Счётчики жанров нужны, только если у записи мог смениться статус или она появилась/исчезла.
 */
function refreshEntries(queryClient: QueryClient, opts: { genres: boolean }) {
  return queryClient.invalidateQueries({
    queryKey: KEY,
    predicate: (q) => ENTRY_DEPENDENT.includes(String(q.queryKey[1])) || (opts.genres && q.queryKey[1] === 'facets'),
  });
}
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
      const query = { status: view.status ?? undefined, sort: view.sort, genre_id: view.genre_id ?? undefined, rating: view.rating ?? undefined, tracked: view.tracked ? true : undefined, cursor: pageParam, limit: PAGE_SIZE };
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

/**
 * Продолжения того, что пользователь смотрит или досмотрел (рекомендации без нейросети). Пока функция выключена, API отвечает `404`: запрос
 * не повторяется, а блок просто не показывается.
 */
export function useContinuations() {
  return useQuery({
    queryKey: [...KEY, 'continuations'],
    retry: false,
    staleTime: 60_000,
    queryFn: async () => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations/continuations');
      if (!data) throw error ?? new Error('continuations');
      return data;
    },
  });
}

/** «Вернуться к отложенному»: записи в статусе «отложено», лучшие франшизы первыми. Пока функция выключена, API отвечает `404`: блока просто нет. */
export function useOnHold() {
  return useQuery({
    queryKey: [...KEY, 'on-hold'],
    retry: false,
    staleTime: 60_000,
    queryFn: async () => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations/on-hold');
      if (!data) throw error ?? new Error('on-hold');
      return data;
    },
  });
}

/** Настройки дневника; сайту нужна «по франшизам». Остальные поля при сохранении уходят как есть. */
export function useDiarySettings() {
  return useQuery({
    queryKey: [...KEY, 'settings'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/settings')).data!,
  });
}

export type SettingsPatch = Partial<Pick<DiarySettings, 'group_franchises' | 'main_story_only' | 'list_public' | 'notify_new_episodes'>> & { preferred_source?: string };

/**
 * Сохранение настроек дневника. API принимает только свои поля (лишние, как `updated_at`, отвергает), а `list_public`
 * и `notify_new_episodes` обязательны, поэтому тело собирается явно из текущих значений и изменения.
 */
export function useSaveDiarySettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (patch: SettingsPatch) => {
      const client = createSiteClient();
      const current = (await client.GET('/v1/me/diary/settings')).data!;
      const body = { list_public: current.list_public, notify_new_episodes: current.notify_new_episodes, ...patch };
      return (await client.PUT('/v1/me/diary/settings', { body })).data!;
    },
    onSuccess: (settings) => {
      queryClient.setQueryData([...KEY, 'settings'], settings);
      return queryClient.invalidateQueries({ queryKey: KEY, predicate: (q) => q.queryKey[1] !== 'settings' });
    },
  });
}

/** Изменение записи: абсолютные значения; после него список, счётчики и жанры берутся заново. */
export function usePatchEntry() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({ titleId, body }: { titleId: number; body: { progress?: number; rating?: number; status?: Status } }) =>
      (await createSiteClient().PATCH('/v1/me/diary/entries/{title_id}', { params: { path: { title_id: titleId } }, body })).data!,
    // правила API сами двигают статус: первая серия переводит «В планах» в «Смотрю», последняя — в «Просмотрено»
    onSuccess: (data, { body }) => refreshEntries(queryClient, { genres: body.status !== undefined || data.completed_now || body.progress === 0 || body.progress === 1 }),
  });
}

/** Запись дневника по тайтлу для шторки; `404` — тайтла в дневнике нет (шторка тогда не открывается). */
export function useEntry(titleId: number | null) {
  return useQuery({
    queryKey: [...KEY, 'entry', titleId],
    enabled: titleId != null,
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/entries/{title_id}', { params: { path: { title_id: titleId! } } })).data!,
  });
}

/** Карточка тайтла каталога (с записью дневника, если она есть): для тайтлов, которых в дневнике ещё нет, например из расписания. */
export function useTitleCard(id: number | null) {
  return useQuery({
    queryKey: [...KEY, 'card', id],
    enabled: id != null,
    queryFn: async () => (await createSiteClient().GET('/v1/catalog/titles/{id}', { params: { path: { id: id! } } })).data!,
  });
}

/** Экран франшизы: тайтлы каталога в порядке выхода с отметками дневника и записи пользователя. */
export function useFranchise(id: number | null | undefined) {
  return useQuery({
    queryKey: [...KEY, 'franchise', id],
    enabled: id != null,
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/franchises/{id}', { params: { path: { id: id! } } })).data!,
  });
}

export function useRemoveEntry() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (titleId: number) => { await createSiteClient().DELETE('/v1/me/diary/entries/{title_id}', { params: { path: { title_id: titleId } } }); },
    onSuccess: () => refreshEntries(queryClient, { genres: true }),
  });
}

/** Добавить в дневник весь состав франшизы; лимит тарифа API проверяет сам и сообщает `limit_reached`. */
export function useAddFranchise() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (id: number) => (await createSiteClient().POST('/v1/me/diary/franchises/{id}/add-all', { params: { path: { id } }, body: {} })).data!,
    onSuccess: () => refreshEntries(queryClient, { genres: true }),
  });
}

type WatchLink = components['schemas']['WatchLink'];

/** Ссылка «где смотрю» записи; `null` — не задана (API отвечает `404`, это не ошибка экрана). */
export function useWatchLink(titleId: number) {
  return useQuery({
    queryKey: [...KEY, 'link', titleId],
    queryFn: async (): Promise<WatchLink | null> => {
      try {
        return (await createSiteClient().GET('/v1/me/diary/entries/{title_id}/link', { params: { path: { title_id: titleId } } })).data ?? null;
      } catch (e) {
        if (e instanceof ApiError && e.status === 404) return null;
        throw e;
      }
    },
    staleTime: 60_000,
  });
}

/** Ссылки всех записей одним запросом: по ним карточки и баннер показывают «Смотреть», не спрашивая каждую запись отдельно. */
export function useWatchLinkOf(titleId: number) {
  return useQuery({
    queryKey: [...KEY, 'links'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/links')).data!.items,
    select: (items) => items.find((l) => l.title_id === titleId) ?? null,
    staleTime: 60_000,
  });
}

/** Сохранить (заменить) ссылку записи: сохраняется сразу, новый сайт уходит на проверку модераторам. Ответ кладётся прямо в кеш. */
export function usePutWatchLink(titleId: number) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (url: string) => (await createSiteClient().PUT('/v1/me/diary/entries/{title_id}/link', { params: { path: { title_id: titleId } }, body: { url } })).data!,
    onSuccess: (link) => { queryClient.setQueryData([...KEY, 'link', titleId], link); void queryClient.invalidateQueries({ queryKey: [...KEY, 'links'] }); },
  });
}

/** Убрать ссылку записи (повтор безопасен). */
export function useRemoveWatchLink(titleId: number) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async () => { await createSiteClient().DELETE('/v1/me/diary/entries/{title_id}/link', { params: { path: { title_id: titleId } } }); },
    onSuccess: () => { queryClient.setQueryData([...KEY, 'link', titleId], null); void queryClient.invalidateQueries({ queryKey: [...KEY, 'links'] }); },
  });
}

/** Что обновить после смены источника данных: название, обложка и описание тайтла берутся из выбранного источника, поэтому перезапрашиваем записи и карточки. */
function refreshAfterSource(queryClient: QueryClient) {
  return queryClient.invalidateQueries({ queryKey: KEY, predicate: (q) => !['settings', 'list-view'].includes(String(q.queryKey[1])) });
}

/** Выбрать источник данных для одного тайтла (`null` — вернуть общий приоритет). Ответ может предложить применить выбор ко всей франшизе. */
export function usePutTitleSource() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({ titleId, source }: { titleId: number; source: string | null }) =>
      (await createSiteClient().PUT('/v1/me/diary/titles/{title_id}/source', { params: { path: { title_id: titleId } }, body: { source } })).data!,
    onSuccess: () => refreshAfterSource(queryClient),
  });
}

/** Применить источник ко всей франшизе после согласия человека (`null` — сбросить у всех). */
export function usePutFranchiseSource() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, source }: { id: number; source: string | null }) =>
      (await createSiteClient().PUT('/v1/me/diary/franchises/{id}/source', { params: { path: { id } }, body: { source } })).data!,
    onSuccess: () => refreshAfterSource(queryClient),
  });
}
