/**
 * Ключи данных, которые приходят вместе с профилем (`GET /v1/me?start=true`): их кладёт в кеш `features/session/start.ts`, а читают сами фичи своими
 * запросами. Ключ один на обе стороны, иначе фича не нашла бы готовый ответ и спросила бы сервер второй раз.
 */
export const START_KEYS = {
  entitlements: ['plan', 'entitlements'],
  appearance: ['site', 'appearance'],
  access: ['access', 'status'],
  diarySettings: ['diary', 'settings'],
  listView: ['diary', 'list-view'],
} as const;

/** Эти данные обновляются вместе с профилем: сам он перезапрашивается при возврате во вкладку, отдельные запросы за ними не нужны. */
export const WITH_PROFILE = { refetchOnWindowFocus: false, refetchOnReconnect: false } as const;
