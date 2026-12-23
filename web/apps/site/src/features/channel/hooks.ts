import { createSiteClient } from '@anime-hub/api/site';
import type { components } from '@anime-hub/api/site';
import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { useSearchParams } from 'react-router';

export type ChannelPost = components['schemas']['ChannelPost'];
export type DigestTitle = components['schemas']['DigestTitle'];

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

/** Тайтлы дайджеста со статусом в дневнике. Ключ начинается с `diary`: после любого изменения записей список перезапрашивается вместе с ними. */
export function useDigestTitles(id: number) {
  return useQuery({
    queryKey: ['diary', 'digest-titles', id],
    queryFn: async ({ signal }) =>
      (await createSiteClient().GET('/v1/site/channel/{message_id}/titles', { params: { path: { message_id: id } }, signal })).data!,
    staleTime: 60_000,
  });
}

const ISSUE = 'issue';

/** Открыт ли список тайтлов дайджеста: хранится в адресе (`?issue=`), как и шторка тайтла, — «Назад» его закрывает. Шторка тайтла ложится поверх. */
export function useIssue(): [number | null, (id: number | null) => void] {
  const [params, setParams] = useSearchParams();
  const set = (id: number | null) => setParams((prev) => {
    const next = new URLSearchParams(prev);
    if (id == null) next.delete(ISSUE);
    else next.set(ISSUE, String(id));
    return next;
  });
  return [Number(params.get(ISSUE)) || null, set];
}
