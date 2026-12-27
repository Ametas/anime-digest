import type { components } from '@anime-hub/api/site';
import type { QueryClient } from '@tanstack/react-query';
import { START_KEYS } from '../../startKeys';

type Start = components['schemas']['Start'];

/**
 * Раскладывает ответ профиля по кешам фич: первый экран не ждёт их отдельных запросов. `askedAt` — когда спросили: то, что успело обновиться позже,
 * не трогаем. Вид списка и настройки дневника человек меняет сам и видит сразу, до ответа сервера, поэтому их кладём только в пустой кеш.
 */
export function seedStart(client: QueryClient, start: Start, askedAt: number): void {
  const fresher = (key: readonly unknown[], value: unknown) => {
    if ((client.getQueryState(key)?.dataUpdatedAt ?? 0) < askedAt) client.setQueryData(key, value);
  };
  const once = (key: readonly unknown[], value: unknown) => {
    if (client.getQueryData(key) === undefined) client.setQueryData(key, value);
  };
  fresher(START_KEYS.entitlements, start.entitlements);
  fresher(START_KEYS.appearance, start.appearance);
  // поля нет — сервер не знал ответа сразу: спросит сама фича
  if (start.access !== undefined) fresher(START_KEYS.access, start.access);
  once(START_KEYS.diarySettings, start.diary_settings);
  once(START_KEYS.listView, start.list_view);
}
