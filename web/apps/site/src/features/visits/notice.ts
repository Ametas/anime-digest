import { useSyncExternalStore } from 'react';

/** `seen` — уведомление прочитано, `off` — человек отказался от учёта. Решает сервер (cookie отказа), здесь только память этого браузера. */
export type Notice = 'seen' | 'off' | null;

const KEY = 'visits-notice';
const listeners = new Set<() => void>();
let current: Notice | undefined;

export function notice(): Notice {
  if (current !== undefined) return current;
  try {
    const raw = localStorage.getItem(KEY);
    current = raw === 'seen' || raw === 'off' ? raw : null;
  } catch {
    // без хранилища уведомление появится снова, это не страшно
    current = null;
  }
  return current;
}

export function setNotice(next: Notice): void {
  current = next;
  try {
    if (next) localStorage.setItem(KEY, next);
    else localStorage.removeItem(KEY);
  } catch {
    // без хранилища ответ живёт до перезагрузки
  }
  listeners.forEach((l) => l());
}

export function useNotice(): Notice {
  return useSyncExternalStore((cb) => { listeners.add(cb); return () => { listeners.delete(cb); }; }, notice);
}

/** Для тестов: забыть прочитанное. */
export function resetNoticeCache(): void {
  current = undefined;
}
