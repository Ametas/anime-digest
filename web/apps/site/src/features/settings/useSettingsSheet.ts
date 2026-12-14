import { useSearchParams } from 'react-router';

const KEY = 'settings';

/**
 * Открыта ли шторка настроек — хранится в адресе (`?settings=1`), как у шторки тайтла: её можно открыть с любого экрана,
 * «Назад» закрывает, ссылкой можно поделиться. Остальные параметры адреса (фильтры экрана, открытый тайтл) не трогаем.
 */
export function useSettingsSheet() {
  const [params, setParams] = useSearchParams();
  const set = (on: boolean) => setParams((prev) => {
    const next = new URLSearchParams(prev);
    if (on) next.set(KEY, '1'); else next.delete(KEY);
    return next;
  });
  const withKey = new URLSearchParams(params);
  withKey.set(KEY, '1');
  return { open: params.has(KEY), /** Строка запроса для ссылки «Настройки» (текущие параметры и `settings=1`). */ search: `?${withKey}`, show: () => set(true), hide: () => set(false) };
}
