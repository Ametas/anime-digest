import { createApiClient } from './client';
import type { paths } from './site.gen';

export type { components, paths } from './site.gen';
export { ApiError } from './client';

/** Клиент публичного API. Админских путей в его типах нет. */
export const createSiteClient = (baseUrl?: string) => createApiClient<paths>(baseUrl ? { baseUrl } : {});

/** Куда Telegram возвращает пользователя после виджета: сюда же уходит метка начатого входа (защита от login CSRF). */
export function telegramCallbackPath(state: string): string {
  return `/api/v1/auth/telegram/callback?state=${encodeURIComponent(state)}`;
}
