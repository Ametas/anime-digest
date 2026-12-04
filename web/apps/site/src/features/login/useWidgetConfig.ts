import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

/**
 * Имя бота и метка входа. Метка одноразовая и ставится в cookie ответом, поэтому кеш не нужен:
 * `gcTime: 0` и `staleTime: Infinity` — один запрос на страницу, без фоновых повторов, которые подменили бы метку.
 */
export function useWidgetConfig() {
  return useQuery({
    queryKey: ['telegram-widget'],
    queryFn: async () => {
      const { data } = await createSiteClient().GET('/v1/auth/telegram/widget');
      if (!data) throw new Error('widget config is empty');
      return data;
    },
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    refetchOnWindowFocus: false,
  });
}
