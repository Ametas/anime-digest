import { createSiteClient } from '@anime-hub/api/site';
import { useMutation } from '@tanstack/react-query';
import { leave } from './paths';

/** Выход: сервер отзывает сессию и стирает cookie, затем полная загрузка страницы входа (кеш запросов не переживает выход). */
export function useLogout() {
  const run = useMutation({
    mutationFn: () => createSiteClient().POST('/v1/auth/logout'),
    onSettled: leave,
  });
  return { start: () => run.mutate(), busy: run.isPending };
}
