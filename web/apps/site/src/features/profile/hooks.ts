import { type components, createSiteClient } from '@anime-hub/api/site';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

export type ProfileSettings = components['schemas']['ProfileSettings'];
export type ProfileBlock = 'stats' | 'watching' | 'favorites' | 'genres' | 'activity' | 'mutual' | 'achievements';
export type Profile = components['schemas']['PersonProfile'];

const KEY = ['profile'] as const;

/** Мой профиль: целиком, с признаком тарифа. Права и состав решает API. */
export function useMyProfile() {
  return useQuery({
    queryKey: [...KEY, 'me'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/profile', { signal })).data!,
  });
}

/** Профиль друга по связи: ровно то, что он разрешил. Не кешируется надолго: отзыв доступа действует сразу. */
export function useFriendProfile(linkId: number) {
  return useQuery({
    queryKey: [...KEY, 'friend', linkId],
    queryFn: async ({ signal }) =>
      (await createSiteClient().GET('/v1/me/friends/{link_id}/profile', { params: { path: { link_id: linkId } }, signal })).data!,
    staleTime: 0,
    retry: false,
  });
}

/** Что я показываю в профиле друзьям (выключатели блоков поверх уровня доступа). */
export function useProfileSettings() {
  return useQuery({
    queryKey: [...KEY, 'settings'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/profile/settings', { signal })).data!,
  });
}

/** Меняет один выключатель; частичное тело, ответ API — новое серверное значение. Изменения идут одной очередью. */
export function useSaveProfileSettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationKey: [...KEY, 'save-settings'],
    scope: { id: 'profile-settings' },
    mutationFn: async (patch: Partial<Record<`show_${ProfileBlock}`, boolean>>) =>
      (await createSiteClient().PUT('/v1/me/profile/settings', { body: patch })).data!,
    onSuccess: (settings) => queryClient.setQueryData([...KEY, 'settings'], settings),
  });
}
