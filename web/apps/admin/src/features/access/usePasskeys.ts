import { createPasskey } from '@anime-hub/shell';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

const KEY = ['admin', 'passkeys'] as const;

export function usePasskeys() {
  return useQuery({
    queryKey: KEY,
    queryFn: async () => (await adminApi.GET('/v1/admin/passkeys')).data ?? [],
  });
}

/** Добавление ключа в два шага: параметры сервера, окно ключа в браузере, ответ на сервер. `false` — человек отказался в окне ключа. */
export function useAddPasskey() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (name: string) => {
      const options = (await adminApi.POST('/v1/admin/passkeys/options')).data?.options;
      const created = await createPasskey((options ?? {}) as Record<string, unknown>);
      if (!created) return false;
      await adminApi.POST('/v1/admin/passkeys', { body: { name, ...created } });
      return true;
    },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: KEY }),
  });
}

export function useRemovePasskey() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => adminApi.DELETE('/v1/admin/passkeys/{id}', { params: { path: { id } } }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: KEY }),
  });
}
