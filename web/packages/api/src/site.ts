import { createApiClient } from './client';
import type { paths } from './site.gen';

export type { components, paths } from './site.gen';
export { ApiError } from './client';

/** Язык страницы (`<html lang>`): его ставит сайт до первого запроса (`features/language`). */
const pageLanguage = () => (typeof document === 'undefined' ? '' : document.documentElement.lang);

/**
 * Клиент публичного API. Админских путей в его типах нет. Открытые ручки не знают, кто спрашивает, поэтому язык страницы идёт к ним параметром `lang`;
 * русский — по умолчанию. Личные ручки берут язык из профиля.
 */
export function createSiteClient(baseUrl?: string) {
  const client = createApiClient<paths>(baseUrl ? { baseUrl } : {});
  client.use({
    onRequest({ request, schemaPath }) {
      if (request.method !== 'GET' || !schemaPath.startsWith('/v1/public/') || pageLanguage() !== 'en') return undefined;
      const url = new URL(request.url);
      url.searchParams.set('lang', 'en');
      return new Request(url, request);
    },
  });
  return client;
}
