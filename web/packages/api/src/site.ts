import { createApiClient } from './client';
import type { paths } from './site.gen';

export type { components, paths } from './site.gen';
export { ApiError } from './client';

/** Клиент публичного API. Админских путей в его типах нет. */
export const createSiteClient = (baseUrl?: string) => createApiClient<paths>(baseUrl ? { baseUrl } : {});
