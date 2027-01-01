import { type components, createSiteClient } from '@anime-hub/api/site';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { goToService, type LoginService, type OauthProvider } from './model';

export type Login = components['schemas']['Login'];

const LOGINS_KEY = ['logins'] as const;

/** Сервисы входа, кроме Telegram, для которых у сайта есть ключи. Не ответил — остаётся один Telegram. */
export function useLoginProviders() {
  return useQuery({
    queryKey: ['login-providers'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/auth/providers', { signal })).data!.items,
    staleTime: Infinity,
  });
}

/** Что сольётся, если подтвердить объединение двух моих аккаунтов. Отказ не повторяем: предложение устарело. */
export function useMergePreview() {
  return useQuery({
    queryKey: ['merge'],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/auth/merge', { signal })).data!,
    staleTime: Infinity,
    retry: false,
  });
}

export function useMerge(onDone: () => void) {
  return useMutation({ mutationFn: () => createSiteClient().POST('/v1/auth/merge'), onSuccess: onDone });
}

/** Мои способы входа. */
export function useLogins() {
  return useQuery({
    queryKey: LOGINS_KEY,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/logins', { signal })).data!,
  });
}

/** Уходит к сервису, чтобы привязать его; при удаче страница меняется, поэтому «готово» здесь нет. */
export function useLinkService() {
  return useMutation({ mutationFn: (service: LoginService) => goToService(service, { link: true }) });
}

export function useUnlink() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationKey: LOGINS_KEY,
    scope: { id: 'logins' },
    mutationFn: async (provider: OauthProvider) => (await createSiteClient().DELETE('/v1/me/logins/{provider}', { params: { path: { provider } } })).data!,
    onSuccess: (data) => queryClient.setQueryData(LOGINS_KEY, data),
  });
}
