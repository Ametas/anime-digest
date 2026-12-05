import { createAdminClient } from '@anime-hub/api/admin';

/** Единственный клиент админского API приложения (cookie `__Host-admin` уходит сама, CSRF-заголовок ставит клиент). */
export const adminApi = createAdminClient();
