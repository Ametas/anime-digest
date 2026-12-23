import { useEffect, useSyncExternalStore } from 'react';

/**
 * «Сцена»: экран, где говорит конкретный маскот (чат), просит показать на фоне именно его, а не маскота дня. Личные настройки при этом не меняются:
 * ушли с экрана — вернулся прежний. Выключенный фон так и остаётся выключенным.
 */
let guest: string | null = null;
const listeners = new Set<() => void>();

function invite(id: string | null) {
  guest = id;
  listeners.forEach((l) => l());
}

/** Пока компонент на экране, на фоне стоит этот маскот; `null` — никого не зовём. */
export function useStageMascot(id: string | null): void {
  useEffect(() => {
    if (id === null) return;
    invite(id);
    return () => invite(null);
  }, [id]);
}

/** Кого сейчас позвали на фон. */
export function useStageGuest(): string | null {
  return useSyncExternalStore((cb) => { listeners.add(cb); return () => { listeners.delete(cb); }; }, () => guest);
}
