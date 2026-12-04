/**
 * Метка админского бандла. `bundle-guard` ищет её в `apps/site/dist`: найдёт — сборка сайта падает.
 * Значение держится в одном месте с `web/scripts/bundle-markers.json`.
 */
export const ADMIN_BUNDLE_MARKER = 'anime-hub-admin-bundle';
