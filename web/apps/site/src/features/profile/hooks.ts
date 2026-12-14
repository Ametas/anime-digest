import { type components, createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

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
