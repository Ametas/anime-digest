import { createSiteClient } from '@anime-hub/api/site';
import { useMutation } from '@tanstack/react-query';
import { useState } from 'react';
import { ConfirmFailure, type PendingConfirmation, withConfirmation } from './confirm';
import { LOGIN_PAGE } from './paths';

export type LogoutAllFailure = 'denied' | 'expired' | 'failed';

/**
 * «Выйти на всех устройствах»: сервер отзывает все сессии сайта (и админскую) только после «Подтвердить» в боте хаба — скрипт в странице
 * так выкинуть хозяина отовсюду не может. Пока ждём бота, `waiting` несёт ссылку на него; после успеха — страница входа.
 */
export function useLogoutAll() {
  const [waiting, setWaiting] = useState<PendingConfirmation | null>(null);
  const run = useMutation<void, LogoutAllFailure>({
    mutationFn: async () => {
      const api = createSiteClient();
      try {
        await withConfirmation((headers) => api.POST('/v1/auth/logout-all', { headers }), setWaiting);
      } catch (error) {
        throw error instanceof ConfirmFailure ? error.outcome : 'failed';
      }
    },
    onSuccess: () => window.location.assign(LOGIN_PAGE),
  });
  return { start: () => run.mutate(), busy: run.isPending, waiting, failure: run.error ?? null };
}
