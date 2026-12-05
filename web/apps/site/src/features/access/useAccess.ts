import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { getPasskey, isPasskeySupported } from '@anime-hub/shell';
import { useMutation, useQuery } from '@tanstack/react-query';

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

/** Открывает админскую сессию: уже открыта — сразу; нет ключей — подтверждением входа на сайт; есть ключи — passkey. Затем переход в админку. */
async function openAdmin(status: Status): Promise<void> {
  const api = createSiteClient();
  try {
    if (!status.elevated) {
      if (status.passkeys === 0) {
        await api.POST('/v1/auth/access/session');
      } else {
        if (!isPasskeySupported()) throw new Failure('unsupported');
        const { data } = await api.POST('/v1/auth/access/passkey/options');
        const assertion = await getPasskey((data?.options ?? {}) as Record<string, unknown>);
        if (!assertion) throw new Failure('cancelled');
        await api.POST('/v1/auth/access/passkey/verify', { body: assertion });
      }
    }
  } catch (error) {
    if (error instanceof Failure) throw error;
    throw new Failure(error instanceof ApiError && error.code === 'login_rejected' ? 'rejected' : 'failed');
  }
  window.location.assign(ADMIN_PAGE);
}

export function useOpenAdmin() {
  const open = useMutation<void, Failure, Status>({ mutationFn: openAdmin });
  return { open: open.mutate, busy: open.isPending, failure: open.error?.kind ?? null };
}
