import { createSiteClient } from '@anime-hub/api/site';
import { useMutation } from '@tanstack/react-query';
import { leave } from './paths';

/** «Выйти на всех устройствах»: сервер отзывает все сессии сайта (и админскую), затем — страница входа. */
export function useLogoutAll() {
  const run = useMutation({
    mutationFn: () => createSiteClient().POST('/v1/auth/logout-all'),
    onSuccess: leave,
  });
  return { start: () => run.mutate(), busy: run.isPending, failed: run.isError };
}
