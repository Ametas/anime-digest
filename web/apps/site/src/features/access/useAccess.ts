import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { getPasskey, isPasskeySupported } from '@anime-hub/shell';
import { useMutation, useQuery } from '@tanstack/react-query';
import { START_KEYS, WITH_PROFILE } from '../../startKeys';

/** Куда ведёт открытая админская сессия: админка живёт на этом же хосте под своим путём. */
export const ADMIN_PAGE = '/admin/';

/**
 * Состояние админского доступа. Не администратору (и не вошедшему) сервер отвечает 404, и здесь это `null`: строки «Админка» не будет.
 * Проверка членства в чате модерации кешируется на сервере, поэтому лишних вызовов Telegram экран не создаёт.
 */
export function useAccessStatus() {
  return useQuery({
    queryKey: START_KEYS.access,
    queryFn: async ({ signal }) => {
      try {
        const { data } = await createSiteClient().GET('/v1/auth/access/status', { signal });
        return data ?? null;
      } catch (error) {
        if (error instanceof ApiError && error.status === 404) return null;
        throw error;
      }
    },
    staleTime: 5 * 60_000,
    retry: false,
    ...WITH_PROFILE,
  });
}

export type OpenFailure = 'cancelled' | 'unsupported' | 'rejected' | 'failed';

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

/** Открывает админскую сессию, если она ещё не открыта: выбранным способом (подтверждение входа на сайт или passkey). */
async function elevateAdmin({ status, method }: { status: Status; method: OpenMethod }): Promise<void> {
  if (status.elevated) return;
  const api = createSiteClient();
  try {
    if (method === 'confirm') {
      await api.POST('/v1/auth/access/session');
    } else {
      if (!isPasskeySupported()) throw new Failure('unsupported');
      const { data } = await api.POST('/v1/auth/access/passkey/options');
      const assertion = await getPasskey((data?.options ?? {}) as Record<string, unknown>);
      if (!assertion) throw new Failure('cancelled');
      await api.POST('/v1/auth/access/passkey/verify', { body: assertion });
    }
  } catch (error) {
    if (error instanceof Failure) throw error;
    throw new Failure(error instanceof ApiError && error.code === 'login_rejected' ? 'rejected' : 'failed');
  }
}

/** То же и переход в отдельную админку (полная загрузка `/admin/`): для строки в настройках. */
async function openAdmin(args: { status: Status; method: OpenMethod }): Promise<void> {
  await elevateAdmin(args);
  window.location.assign(ADMIN_PAGE);
}

/** Открыть админскую сессию без перехода: админка встраивается в оболочку сайта и грузится сразу после этого. */
export function useElevateAdmin() {
  return useMutation<void, Failure, { status: Status; method: OpenMethod }>({ mutationFn: elevateAdmin });
}

export function useOpenAdmin() {
  const open = useMutation<void, Failure, { status: Status; method: OpenMethod }>({ mutationFn: openAdmin });
  return { open: (status: Status, method: OpenMethod) => open.mutate({ status, method }), busy: open.isPending, failure: open.error?.kind ?? null };
}
