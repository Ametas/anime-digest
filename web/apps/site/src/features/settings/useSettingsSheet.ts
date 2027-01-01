import { useSearchParams } from 'react-router';

/**
 * Шторка, открытая параметром адреса (`?<key>=1`), как у шторки тайтла: её можно открыть с любого экрана, «Назад» закрывает,
 * ссылкой можно поделиться. Остальные параметры адреса (фильтры экрана, открытый тайтл) не трогаем; `without` — какие параметры
 * убрать из ссылки на эту шторку (из меню «Ещё» настройки открываются вместо меню, а не поверх).
 */
export function useParamSheet(key: string, without: readonly string[] = []) {
  const [params, setParams] = useSearchParams();
  const set = (on: boolean) => setParams((prev) => {
    const next = new URLSearchParams(prev);
    if (on) next.set(key, '1'); else next.delete(key);
    return next;
  });
  const withKey = new URLSearchParams(params);
  for (const k of without) withKey.delete(k);
  withKey.set(key, '1');
  return { open: params.has(key), /** Строка запроса для ссылки на шторку (текущие параметры и `<key>=1`). */ search: `?${withKey}`, show: () => set(true), hide: () => set(false) };
}

export const SETTINGS_KEY = 'settings';

/** Шторка настроек: `?settings=1` — список разделов, `?settings=<раздел>` — сразу раздел (`useSettingsPlace`). */
export const useSettingsSheet = (without: readonly string[] = []) => useParamSheet(SETTINGS_KEY, without);
