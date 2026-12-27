import { useState } from 'react';

/**
 * Выбор, который помним на устройстве: вид списка, охват расписания. Это удобство, не данные пользователя, поэтому без хранилища (приватное окно)
 * выбор просто живёт до перезагрузки. Незнакомое значение — значение по умолчанию, первое из списка.
 */
export function useStored<T extends string>(key: string, values: readonly [T, ...T[]]): [T, (value: T) => void] {
  const [value, setValue] = useState<T>(() => {
    try {
      const saved = localStorage.getItem(key);
      return values.find((v) => v === saved) ?? values[0];
    } catch {
      return values[0];
    }
  });
  const change = (next: T) => {
    setValue(next);
    try {
      localStorage.setItem(key, next);
    } catch {
      // без хранилища выбор живёт до перезагрузки
    }
  };
  return [value, change];
}
