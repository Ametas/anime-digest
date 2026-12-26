import { type components, createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { refreshAfterSource } from '../diary/hooks';
import { type Media, mediaQuery } from '../media/model';
import type { InviteTargets } from './model';

const KEY = ['friends'] as const;

export type Level = components['schemas']['Level'];
export type PrefLevel = components['schemas']['PrefLevel'];
export type Status = components['schemas']['Status'];

/** Уровни показа по возрастанию открытости: `none` — ничего, `list` — тайтлы и прогресс, `ratings` — плюс оценки, `history` — плюс лента. */
export const LEVELS = ['none', 'list', 'ratings', 'history'] as const satisfies readonly Level[];

/**
 * Друзья, у которых тайтл есть в дневнике (статус, серия, оценка — в пределах открытого). Один запрос на шторку. Ответ не кешируется надолго:
 * друг мог закрыть дневник, отзыв действует сразу.
 */
export function useTitleFriends(titleId: number) {
  return useQuery({
    queryKey: [...KEY, 'by-title', titleId],
    queryFn: async () => (await createSiteClient().GET('/v1/me/friends/by-title/{title_id}', { params: { path: { title_id: titleId } } })).data!.items,
    staleTime: 0,
  });
}

/** Мои друзья и остаток лимита по тарифу. */
export function useFriends() {
  return useQuery({
    queryKey: [...KEY, 'list'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/friends')).data!,
  });
}

/** Один друг (для шапки страницы его дневника); чужой, удалённый и заблокированный — `404`. */
export function useFriend(linkId: number) {
  return useQuery({
    queryKey: [...KEY, 'one', linkId],
    queryFn: async () => (await createSiteClient().GET('/v1/me/friends/{link_id}', { params: { path: { link_id: linkId } } })).data!,
    retry: false,
  });
}

const PAGE = 20;

/** Раздел дневника друга по выданному им уровню: страницы по курсору, фильтр по статусу. Не кешируется: отзыв доступа действует сразу. */
export function useFriendDiary(linkId: number, media: Media, status: Status | null) {
  return useInfiniteQuery({
    queryKey: [...KEY, 'diary', linkId, media, status],
    initialPageParam: null as string | null,
    queryFn: async ({ pageParam, signal }) =>
      (await createSiteClient().GET('/v1/me/friends/{link_id}/diary', {
        params: { path: { link_id: linkId }, query: { media: mediaQuery(media), status: status ?? undefined, cursor: pageParam ?? undefined, limit: PAGE } },
        signal,
      })).data!,
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    placeholderData: keepPreviousData,
    staleTime: 0,
    retry: false,
  });
}

/** Что смотрят друзья и когда были активны. Не кешируется: друг мог закрыть дневник. */
export function useFriendsNow() {
  return useQuery({
    queryKey: [...KEY, 'now'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/friends/now', { signal })).data!,
    staleTime: 0,
  });
}

const FEED_PAGE = 10;

/** «Что нового»: отметки всех друзей, открывших ленту, страницами по курсору. */
export function useFriendsFeed() {
  return useInfiniteQuery({
    queryKey: [...KEY, 'feed'],
    initialPageParam: null as string | null,
    queryFn: async ({ pageParam, signal }) => (await createSiteClient().GET('/v1/me/friends/feed', { params: { query: { cursor: pageParam ?? undefined, limit: FEED_PAGE } }, signal })).data!,
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    staleTime: 0,
  });
}

/** Тайтл из ленты взяли в планы: в ленте он теперь «в дневнике», в том числе в других строках. */
export function useRefreshFeed() {
  const queryClient = useQueryClient();
  return () => void queryClient.invalidateQueries({ queryKey: [...KEY, 'feed'] });
}

/** Что перезапрашивается после изменения. Без имён — всё о друзьях (связь появилась или исчезла), с именами — только названные запросы. */
function useRefreshFriends(...parts: string[]) {
  const queryClient = useQueryClient();
  return () => Promise.all((parts.length > 0 ? parts.map((p) => [...KEY, p]) : [KEY]).map((queryKey) => queryClient.invalidateQueries({ queryKey })));
}

/** Мои настройки видимости для друзей: общий уровень, имя для друзей, приём рекомендаций. */
export function useFriendSettings() {
  return useQuery({
    queryKey: [...KEY, 'settings'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/friends/settings')).data!,
  });
}

export function usePutFriendSettings() {
  const refresh = useRefreshFriends('settings', 'list', 'one');
  return useMutation({
    mutationFn: async (body: components['schemas']['PutFriendSettings']) => (await createSiteClient().PUT('/v1/me/friends/settings', { body })).data!,
    onSuccess: refresh,
  });
}

/** Личная настройка для одного друга: уровень (или «как у всех») и приём его рекомендаций. */
export function usePutPrefs(linkId: number) {
  const refresh = useRefreshFriends('list', 'one');
  return useMutation({
    mutationFn: async (body: components['schemas']['PutPrefs']) => (await createSiteClient().PUT('/v1/me/friends/{link_id}/prefs', { params: { path: { link_id: linkId } }, body })).data!,
    onSuccess: refresh,
  });
}

export function useRemoveFriend() {
  const refresh = useRefreshFriends();
  return useMutation({
    mutationFn: async (linkId: number) => { await createSiteClient().DELETE('/v1/me/friends/{link_id}', { params: { path: { link_id: linkId } } }); },
    onSuccess: refresh,
  });
}

export function useBlockFriend() {
  const refresh = useRefreshFriends();
  return useMutation({
    mutationFn: async (linkId: number) => { await createSiteClient().POST('/v1/me/friends/{link_id}/block', { params: { path: { link_id: linkId } } }); },
    onSuccess: refresh,
  });
}

export function useBlocks() {
  return useQuery({
    queryKey: [...KEY, 'blocks'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/friends/blocks')).data!,
  });
}

export function useUnblock() {
  const refresh = useRefreshFriends('blocks');
  return useMutation({
    mutationFn: async (id: number) => { await createSiteClient().DELETE('/v1/me/friends/blocks/{id}', { params: { path: { id } } }); },
    onSuccess: refresh,
  });
}

/** Мои приглашения (без кодов: код виден один раз при создании). */
export function useInvites() {
  return useQuery({
    queryKey: [...KEY, 'invites'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/friends/invites')).data!,
  });
}

export function useCreateInvite() {
  const refresh = useRefreshFriends('invites');
  return useMutation({
    mutationFn: async () => (await createSiteClient().POST('/v1/me/friends/invites', { body: {} })).data!,
    onSuccess: refresh,
  });
}

export function useRevokeInvite() {
  const refresh = useRefreshFriends('invites');
  return useMutation({
    mutationFn: async (id: number) => { await createSiteClient().DELETE('/v1/me/friends/invites/{id}', { params: { path: { id } } }); },
    onSuccess: refresh,
  });
}

/** Кто приглашает (предпросмотр кода перед принятием). Любая причина отказа — один и тот же `404`. */
export function usePreviewInvite() {
  return useMutation({
    mutationFn: async (code: string) => (await createSiteClient().POST('/v1/me/friends/invites/preview', { body: { code } })).data!,
  });
}

export function useAcceptInvite() {
  const refresh = useRefreshFriends();
  return useMutation({
    mutationFn: async (code: string) => (await createSiteClient().POST('/v1/me/friends/invites/accept', { body: { code } })).data!,
    onSuccess: refresh,
  });
}

/** Посоветовать тайтл другу. `created: false` — такая рекомендация уже ждёт ответа, лимит не тратится. */
export function useSendShare(titleId: number) {
  return useMutation({
    mutationFn: async (linkId: number) => (await createSiteClient().POST('/v1/me/friends/{link_id}/shares', { params: { path: { link_id: linkId } }, body: { title_id: titleId } })).data!,
  });
}

/** Что советуют мне друзья и ещё ждёт ответа. */
export function useIncomingShares() {
  return useQuery({
    queryKey: [...KEY, 'shares'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/friends/shares', { signal })).data!,
  });
}

/** Ответ на рекомендацию: взять в дневник («в планах») или убрать. Отправитель об отказе не узнаёт. */
export function useAnswerShare() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async ({ id, accept }: { id: number; accept: boolean }) => {
      const params = { params: { path: { id } } };
      if (accept) await createSiteClient().POST('/v1/me/friends/shares/{id}/accept', params);
      else await createSiteClient().POST('/v1/me/friends/shares/{id}/decline', params);
    },
    onSuccess: (_, { accept }) => {
      if (accept) void refreshAfterSource(queryClient);
      return queryClient.invalidateQueries({ queryKey: [...KEY, 'shares'] });
    },
  });
}

const bots = {
  queryKey: [...KEY, 'bots'],
  queryFn: async () => (await createSiteClient().GET('/v1/bots')).data!,
  staleTime: Infinity,
};

/** Адрес бота дневника: он присылает уведомления. */
export function useDiaryBotUrl() {
  return useQuery({ ...bots, select: (list) => list.find((b) => b.code === 'diary')?.url ?? null });
}

/** Куда вести по приглашению в друзья. */
export function useInviteTargets() {
  return useQuery({ ...bots, select: (list): InviteTargets => ({ app: list.find((b) => b.code === 'hub')?.app_url, bot: list.find((b) => b.code === 'diary')?.url }) });
}
