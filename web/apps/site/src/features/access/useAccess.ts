import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { getPasskey, isPasskeySupported } from '@anime-hub/shell';
import { useMutation, useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { ConfirmFailure, type PendingConfirmation, withConfirmation } from '../session';

/** Куда ведёт открытая админская сессия: админка живёт на этом же хосте под своим путём. */
export const ADMIN_PAGE = '/admin/';

/**
 * Состояние админского доступа. Не администратору (и не вошедшему) сервер отвечает 404, и здесь это `null`: строки «Админка» не будет.
 * Проверка членства в чате модерации кешируется на сервере, поэтому лишних вызовов Telegram экран не создаёт.
 */
export function useAccessStatus() {
  return useQuery({
    queryKey: ['access', 'status'],
    queryFn: async () => {
      try {
        const { data } = await createSiteClient().GET('/v1/auth/access/status');
        return data ?? null;
      } catch (error) {
        if (error instanceof ApiError && error.status === 404) return null;
        throw error;
      }
    },
    staleTime: 5 * 60_000,
    retry: false,
    refetchOnWindowFocus: false,
  });
}

export type OpenFailure = 'cancelled' | 'unsupported' | 'rejected' | 'denied' | 'expired' | 'failed';

class Failure extends Error {
  constructor(readonly kind: OpenFailure) {
    super(kind);
  }
}

interface Status {
  passkeys: number;
  elevated: boolean;
}

/** Способ открыть админскую сессию: подтверждение входом на сайт или passkey (равноправные альтернативы). */
export type OpenMethod = 'confirm' | 'passkey';

interface ElevateArgs {
  status: Status;
  method: OpenMethod;
  /** Ждём «Подтвердить» в боте хаба (запрос со ссылкой) или ожидание закончилось (`null`). */
  onWait?: (pending: PendingConfirmation | null) => void;
  signal?: AbortSignal;
}

/**
 * Открывает админскую сессию, если она ещё не открыта: выбранным способом. По сессии сайта — только после «Подтвердить» в боте хаба
 * (скрипт в странице этого сделать не может); passkey — свой путь без бота.
 */
async function elevateAdmin({ status, method, onWait = () => {}, signal }: ElevateArgs): Promise<void> {
  if (status.elevated) return;
  const api = createSiteClient();
  try {
    if (method === 'confirm') {
      await withConfirmation((headers) => api.POST('/v1/auth/access/session', { headers, signal }), onWait, signal);
    } else {
      if (!isPasskeySupported()) throw new Failure('unsupported');
      const { data } = await api.POST('/v1/auth/access/passkey/options');
      const assertion = await getPasskey((data?.options ?? {}) as Record<string, unknown>);
      if (!assertion) throw new Failure('cancelled');
      await api.POST('/v1/auth/access/passkey/verify', { body: assertion });
    }
  } catch (error) {
    if (error instanceof Failure) throw error;
    if (error instanceof ConfirmFailure) throw new Failure(error.outcome);
    throw new Failure(error instanceof ApiError && error.code === 'login_rejected' ? 'rejected' : 'failed');
  }
}

/** То же и переход в отдельную админку (полная загрузка `/admin/`): для строки в настройках. */
async function openAdmin(args: ElevateArgs): Promise<void> {
  await elevateAdmin(args);
  window.location.assign(ADMIN_PAGE);
}

/** Открыть админскую сессию без перехода: админка встраивается в оболочку сайта и грузится сразу после этого. `waiting` — ждём бота. */
export function useElevateAdmin() {
  const [waiting, setWaiting] = useState<PendingConfirmation | null>(null);
  const elevate = useMutation<void, Failure, ElevateArgs>({ mutationFn: (args) => elevateAdmin({ ...args, onWait: setWaiting }) });
  return { ...elevate, waiting };
}

export function useOpenAdmin() {
  const [waiting, setWaiting] = useState<PendingConfirmation | null>(null);
  const open = useMutation<void, Failure, ElevateArgs>({ mutationFn: (args) => openAdmin({ ...args, onWait: setWaiting }) });
  return { open: (status: Status, method: OpenMethod) => open.mutate({ status, method }), busy: open.isPending, failure: open.error?.kind ?? null, waiting };
}
