import type { components } from '@anime-hub/api/site';
import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, type InfiniteData, mutationOptions, type QueryClient, type QueryFilters, useMutationState, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { type DiarySettings, type Entry, type GroupedItem, type ListView, maxProgress, maxVolumes, type Status } from './model';
import { type Media, mediaQuery } from '../media/model';
import { haptic } from '../telegram';
import { START_KEYS } from '../../startKeys';

const KEY = ['diary'] as const;

/** Что на экране зависит от записей: список, счётчики, «Продолжить», шторки. Настройки, вид списка и карточки каталога не перезапрашиваем. */
const ENTRY_DEPENDENT = ['groups', 'entries', 'summary', 'continue', 'watching', 'digest-titles', 'popular', 'entry', 'franchise', 'continuations'];

/**
 * После изменения записей перезапрашивается только зависимое от них (а не весь дневник): одно нажатие «±1 серия» не должно
 * плодить десяток запросов. Счётчики жанров нужны, только если у записи мог смениться статус или она появилась/исчезла.
 */
function refreshEntries(queryClient: QueryClient, opts: { genres: boolean; patched?: boolean }) {
  return queryClient.invalidateQueries({
    queryKey: KEY,
    predicate: (q) => {
      const kind = q.queryKey[1];
      if (kind === 'entry' && opts.patched) return false;
      return ENTRY_DEPENDENT.includes(String(kind)) || (opts.genres && kind === 'facets');
    },
  });
}
const PAGE_SIZE = 20;

/** Вид списка, который помнит API: бот и сайт открывают дневник в том виде, в каком его оставили. */
export function useListView() {
  return useQuery({
    queryKey: START_KEYS.listView,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/list-view', { signal })).data!,
    staleTime: Infinity,
  });
}

/** Запоминает вид сразу в кеше, не дожидаясь ответа: переключение вкладки не мигает. */
export function useSaveListView() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationKey: [...KEY, 'save-view'],
    scope: { id: 'diary-list-view' },
    mutationFn: async (view: ListView) => (await createSiteClient().PUT('/v1/me/diary/list-view', { body: view })).data!,
    onMutate: (view) => queryClient.setQueryData(START_KEYS.listView, view),
    onError: () => {
      if (queryClient.isMutating({ mutationKey: [...KEY, 'save-view'] }) === 1) {
        return queryClient.invalidateQueries({ queryKey: START_KEYS.listView });
      }
    },
  });
}

/** Счётчики вкладок (по строкам списка с франшизами) и остаток лимита тарифа — всё из API. У аниме и манги они свои. */
export function useSummary(media: Media = 'anime') {
  return useQuery({
    queryKey: [...KEY, 'summary', media],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/summary', { signal, params: { query: { media: mediaQuery(media) } } })).data!,
  });
}

export function useFacets(status: Status | null, genreId: number | null, media: Media) {
  return useQuery({
    queryKey: [...KEY, 'facets', status, genreId, media],
    queryFn: async ({ signal }) =>
      (await createSiteClient().GET('/v1/me/diary/facets', { signal, params: { query: { status: status ?? undefined, genre_id: genreId ?? undefined, media: mediaQuery(media) } } })).data!,
    placeholderData: keepPreviousData,
  });
}

/**
 * Страницы списка; следующая страница — по курсору из ответа. С группировкой это `/groups` (франшиза — одна строка),
 * без неё — плоский `/entries`, приведённый к тому же виду строк.
 */
export function useRows(view: ListView, grouped: boolean, media: Media) {
  return useInfiniteQuery({
    queryKey: [...KEY, grouped ? 'groups' : 'entries', view, media],
    initialPageParam: undefined as string | undefined,
    queryFn: async ({ pageParam, signal }): Promise<{ items: GroupedItem[]; next_cursor?: string | null }> => {
      const query = { status: view.status ?? undefined, sort: view.sort, genre_id: view.genre_id ?? undefined, rating: view.rating ?? undefined, tracked: view.tracked ? true : undefined, media: mediaQuery(media), cursor: pageParam, limit: PAGE_SIZE };
      if (grouped) return (await createSiteClient().GET('/v1/me/diary/groups', { params: { query }, signal })).data!;
      const page = (await createSiteClient().GET('/v1/me/diary/entries', { params: { query }, signal })).data!;
      return { items: page.items.map((entry) => ({ entry })), next_cursor: page.next_cursor };
    },
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    placeholderData: keepPreviousData,
  });
}

/** Последняя запись «Смотрю» (у манги — «Читаю»): из неё делается блок «Продолжить». */
export function useContinue(media: Media = 'anime') {
  return useQuery({
    queryKey: [...KEY, 'continue', media],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/entries', { signal, params: { query: { status: 'watching', sort: 'recent', limit: 1, media: mediaQuery(media) } } })).data!.items[0] ?? null,
  });
}

/** Свежие записи «Смотрю» для «Вашего вечера». */
export function useWatching() {
  return useQuery({
    queryKey: [...KEY, 'watching'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/entries', { params: { query: { status: 'watching', sort: 'recent', limit: PAGE_SIZE } }, signal })).data!.items,
  });
}

/**
 * Продолжения того, что пользователь смотрит или досмотрел (рекомендации без нейросети). Пока функция выключена, API отвечает `404`: запрос
 * не повторяется, а блок просто не показывается.
 */
export function useContinuations(media: Media = 'anime') {
  return useQuery({
    queryKey: [...KEY, 'continuations', media],
    retry: false,
    staleTime: 60_000,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/me/recommendations/continuations', { params: { query: { media: mediaQuery(media) } }, signal });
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
    queryKey: START_KEYS.diarySettings,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/diary/settings', { signal })).data!,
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
      // выбранный источник задаёт и то, где искать дальше каталога
      void queryClient.invalidateQueries({ queryKey: ['search'] });
      return queryClient.invalidateQueries({ queryKey: KEY, predicate: (q) => q.queryKey[1] !== 'settings' });
    },
  });
}

const PATCH_ENTRY = [...KEY, 'patch-entry'] as const;
type EntryChange = { titleId: number; body: { progress?: number; progress_volumes?: number; rating?: number | null; status?: Status; note?: string | null; expected_updated_at?: string } };
/** Что считаем кнопками ±1: серии (у манги — главы) или тома. */
export type Counter = 'progress' | 'progress_volumes';

/** Одна подписка на список. Пока API сохраняет изменения, показываем выбор во всех видимых копиях
 * записи. Кеш остаётся серверным: при ошибке временные значения исчезают вместе с мутацией. */
export function useEntryPreview() {
  const changes = useMutationState({
    filters: { mutationKey: PATCH_ENTRY, status: 'pending' },
    select: (mutation) => mutation.state.variables as EntryChange,
  });
  const edits = new Map<number, EntryChange['body']>();
  for (const { titleId, body } of changes) edits.set(titleId, { ...edits.get(titleId), ...body });
  return (saved: Entry) => {
    const edit = edits.get(saved.title.id);
    // Только смена статуса может сбросить или заполнить прогресс по правилам API.
    return { entry: edit ? { ...saved, ...edit } : saved, saving: edit?.status !== undefined };
  };
}

const pendingPatches = (client: QueryClient, id: number | undefined) => client.getMutationCache().findAll({ mutationKey: [...PATCH_ENTRY, id], status: 'pending' });

/** Общая очередь записи для карточки, шторки, «Продолжить» и команд дневника. Разные тайтлы сохраняются независимо. */
export function patchEntryOptions(client: QueryClient, id: number | undefined) {
  const pending = () => pendingPatches(client, id);
  return mutationOptions({
    mutationKey: [...PATCH_ENTRY, id],
    scope: { id: `diary-entry-${id}` },
    mutationFn: async ({ titleId, body }: EntryChange) =>
      (await createSiteClient().PATCH('/v1/me/diary/entries/{title_id}', { params: { path: { title_id: titleId } }, body })).data!,
    onSuccess: async (data, { titleId, body }) => {
      if (data.completed_now) haptic('done');
      // PATCH уже вернул полную запись. Старый GET не должен затереть подтверждённое значение.
      const queryKey = [...KEY, 'entry', titleId];
      await client.cancelQueries({ queryKey });
      // карточка каталога зависит от записи только здесь: досмотрели — маскот может позвать в мангу, вернулись — приглашения нет
      if (client.getQueryData<Entry>(queryKey)?.status !== data.status) void client.invalidateQueries({ queryKey: [...KEY, 'card', titleId] });
      client.setQueryData(queryKey, data);
      const genres = body.status !== undefined || data.completed_now || body.progress === 0 || body.progress === 1;
      if (body.progress != null && pending().length > 1) {
        if (genres) await client.invalidateQueries({ queryKey: [...KEY, 'facets'] });
        return;
      }
      await refreshEntries(client, { genres, patched: true });
    },
    // При отказе последнего PATCH предыдущие шаги могли уже сохраниться.
    onError: () => pending().length === 1 ? refreshEntries(client, { genres: true }) : undefined,
  });
}

export function usePatchEntry(id: number | undefined) {
  const client = useQueryClient();
  const patch = useMutation(patchEntryOptions(client, id));

  // Два клика могут попасть в один кадр до следующего рендера.
  function step(entry: Entry, delta: 1 | -1, counter: Counter = 'progress') {
    haptic('tap');
    const changes = pendingPatches(client, id).map((m) => m.state.variables as EntryChange);
    const current = changes.findLast((c) => c.body[counter] != null)?.body[counter] ?? entry[counter] ?? 0;
    const next = current + delta;
    if (next >= 0 && next <= (counter === 'progress' ? maxProgress(entry) : maxVolumes(entry))) {
      patch.mutate({ titleId: entry.title.id, body: { [counter]: next } });
    }
  }
  return { mutate: patch.mutate, isPending: patch.isPending, step };
}

/** Для первого кадра шторки берём запись только с открытого экрана. GET всё равно проверит её. */
function visibleEntry(client: QueryClient, id: number | null) {
  if (id == null) return;
  const active = { type: 'active', predicate: (q) => !q.state.isInvalidated } satisfies QueryFilters;
  for (const [, latest] of client.getQueriesData<Entry | null>({ ...active, queryKey: [...KEY, 'continue'] })) {
    if (latest?.title.id === id) return latest;
  }
  for (const [, data] of client.getQueriesData<{ entries: Entry[] }>({ ...active, queryKey: [...KEY, 'franchise'] })) {
    const found = data?.entries.find((e) => e.title.id === id);
    if (found) return found;
  }
  for (const kind of ['groups', 'entries']) {
    for (const [, data] of client.getQueriesData<InfiniteData<{ items: GroupedItem[] }>>({ ...active, queryKey: [...KEY, kind] })) {
      for (const page of data?.pages ?? []) {
        const found = page.items.find((item) => item.entry?.title.id === id);
        if (found?.entry) return found.entry;
      }
    }
  }
}

/** Запись дневника по тайтлу для шторки; `404` — тайтла в дневнике нет (шторка тогда не открывается). */
export function useEntry(titleId: number | null) {
  const client = useQueryClient();
  return useQuery({
    queryKey: [...KEY, 'entry', titleId],
    placeholderData: () => visibleEntry(client, titleId),
    enabled: titleId != null,
    queryFn: async () => (await createSiteClient().GET('/v1/me/diary/entries/{title_id}', { params: { path: { title_id: titleId! } } })).data!,
  });
}

/** Карточка тайтла каталога (с записью дневника, если она есть): для тайтлов, которых в дневнике ещё нет, например из расписания.
 * `guest` — без входа: публичная ручка, без записи дневника и личных настроек. */
export function useTitleCard(id: number | null, guest = false) {
  return useQuery({
    queryKey: [...KEY, 'card', id, guest],
    enabled: id != null,
    queryFn: async ({ signal }) => {
      const client = createSiteClient();
      const res = guest
        ? await client.GET('/v1/public/titles/{id}', { signal, params: { path: { id: id! } } })
        : await client.GET('/v1/catalog/titles/{id}', { signal, params: { path: { id: id! } } });
      return res.data!;
    },
  });
}

/** Экран франшизы: тайтлы каталога в порядке выхода с отметками дневника и записи пользователя. `mainOnly` — только основная история
 * (по умолчанию как в настройках); `guest` — без входа: публичная ручка, без отметок дневника. */
export function useFranchise(id: number | null | undefined, mainOnly?: boolean, guest = false) {
  return useQuery({
    queryKey: [...KEY, 'franchise', id, mainOnly ?? null, guest],
    enabled: id != null,
    queryFn: async ({ signal }) => {
      const client = createSiteClient();
      const res = guest
        ? await client.GET('/v1/public/franchises/{id}', { signal, params: { path: { id: id! }, query: { main_only: mainOnly } } })
        : await client.GET('/v1/me/diary/franchises/{id}', { signal, params: { path: { id: id! }, query: { main_only: mainOnly } } });
      return res.data!;
    },
  });
}

export function useRemoveEntry() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (titleId: number) => { await createSiteClient().DELETE('/v1/me/diary/entries/{title_id}', { params: { path: { title_id: titleId } } }); },
    onSuccess: () => refreshEntries(queryClient, { genres: true }),
  });
}

export type InviteAnswer = components['schemas']['InviteAnswer'];

/** Ответ на приглашение маскота в мангу. `refresh` перечитывает карточку аниме: после отмены приглашение возвращается. */
export function useAnswerInvite(animeId: number) {
  const queryClient = useQueryClient();
  const refresh = () => queryClient.invalidateQueries({ queryKey: [...KEY, 'card', animeId] });
  const mutation = useMutation({
    mutationFn: async (answer: InviteAnswer) =>
      (await createSiteClient().POST('/v1/me/diary/manga-invites/{title_id}', { params: { path: { title_id: animeId } }, body: { answer } })).data!,
    onSuccess: (data) => {
      if (data.entry) haptic('done');
      return Promise.all([refresh(), data.entry && refreshEntries(queryClient, { genres: true })]);
    },
  });
  return { ...mutation, refresh };
}

/** Главы манги, знакомые по аниме, теперь и прочитаны. */
export function useMarkKnownRead(titleId: number) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationKey: [...PATCH_ENTRY, titleId],
    scope: { id: `diary-entry-${titleId}` },
    mutationFn: async () => (await createSiteClient().POST('/v1/me/diary/entries/{title_id}/known-read', { params: { path: { title_id: titleId } } })).data!,
    onSuccess: async (data) => {
      queryClient.setQueryData([...KEY, 'entry', titleId], data);
      await refreshEntries(queryClient, { genres: false, patched: true });
    },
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
    queryFn: async () => {
      const { items, players } = (await createSiteClient().GET('/v1/me/diary/links')).data!;
      // Индекс общий для всех карточек. При перерисовке не обходим весь дневник заново.
      const byTitle: Record<number, { link?: typeof items[number]; player?: components['schemas']['DiaryPlayer'] }> = {};
      for (const link of items) byTitle[link.title_id] = { link };
      for (const player of players ?? []) byTitle[player.title_id] = { ...byTitle[player.title_id], player };
      return byTitle;
    },
    select: (byTitle) => byTitle[titleId] ?? null,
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
export function refreshAfterSource(queryClient: QueryClient) {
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
