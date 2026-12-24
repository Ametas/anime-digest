import { createSiteClient } from '@anime-hub/api/site';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { setNotice } from './notice';

const CHOICE_KEY = ['visits', 'choice'] as const;

/** Считает ли сервер посещения этого браузера и сколько дней хранит подробности. */
export function useChoice() {
  return useQuery({
    queryKey: CHOICE_KEY,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/public/visit', { signal })).data!,
  });
}

/** Отказ стирает накопленное на сервере; повторное согласие начинает учёт с чистого листа. */
export function useChoose() {
  const cache = useQueryClient();
  return useMutation({
    mutationKey: CHOICE_KEY,
    scope: { id: 'visits-choice' },
    mutationFn: (counted: boolean) => createSiteClient().PUT('/v1/public/visit', { body: { counted } }),
    onSuccess: (_, counted) => {
      setNotice(counted ? 'seen' : 'off');
      return cache.invalidateQueries({ queryKey: CHOICE_KEY });
    },
  });
}
