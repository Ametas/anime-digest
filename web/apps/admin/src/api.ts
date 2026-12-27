import { createAdminClient } from '@anime-hub/api/admin';

/** Единственный клиент админского API приложения (cookie `__Host-admin` уходит сама, CSRF-заголовок ставит клиент). */
export const adminApi = createAdminClient();

/** Ошибка API с текстом `detail` для показа. */
export class AdminError extends Error {
  constructor(public status: number, message: string) { super(message); }
}

/** Данные ответа или `AdminError`: для запросов, чью причину отказа показываем на экране. */
export async function ok<T>(res: { data?: T; error?: unknown; response: Response }): Promise<T> {
  if (res.data !== undefined) return res.data;
  throw new AdminError(res.response.status, (res.error as { detail?: string } | undefined)?.detail ?? String(res.response.status));
}
