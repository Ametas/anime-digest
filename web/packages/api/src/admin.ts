import { createApiClient } from './client';
import type { paths } from './admin.gen';

export type { components, paths } from './admin.gen';
export { ApiError } from './client';

/** Клиент админского API: подключается только в приложении `admin`. */
export const createAdminClient = (baseUrl?: string) => createApiClient<paths>(baseUrl ? { baseUrl } : {});
