import { useState } from 'react';
import { MODES, type ViewMode } from './model';

const KEY = 'diary-mode';

/** Вид списка помним на устройстве: это удобство, не данные пользователя (хранилище может быть недоступно — тогда обложки). */
export function useStoredMode(): [ViewMode, (mode: ViewMode) => void] {
  const [mode, setMode] = useState<ViewMode>(() => {
    try {
      const saved = localStorage.getItem(KEY);
      return MODES.find((m) => m === saved) ?? 'covers';
    } catch {
      return 'covers';
    }
  });
  const change = (next: ViewMode) => {
    setMode(next);
    try {
      localStorage.setItem(KEY, next);
    } catch {
      // без хранилища вид живёт до перезагрузки
    }
  };
  return [mode, change];
}
