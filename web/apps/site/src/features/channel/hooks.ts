import { createSiteClient } from '@anime-hub/api/site';
import type { components } from '@anime-hub/api/site';
import { useInfiniteQuery } from '@tanstack/react-query';

export type ChannelPost = components['schemas']['ChannelPost'];

/** Посты паблика и свежий дайджест (он приходит с первой страницей). Лента и карточка дайджеста берут один и тот же ответ. */
export function useChannel() {
  return useInfiniteQuery({
    queryKey: ['channel'],
    initialPageParam: undefined as number | undefined,
    queryFn: async ({ pageParam, signal }) =>
      (await createSiteClient().GET('/v1/site/channel', { params: { query: { before: pageParam } }, signal })).data!,
    getNextPageParam: (last) => last.next ?? undefined,
    staleTime: 60_000,
  });
}
