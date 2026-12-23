import { useSyncExternalStore } from 'react';
import { isMascotChoice, isPoseChoice } from './mascots';
import { DEFAULT_PREFS, LOOKS, type Look, type Prefs, SEASONS, type Season } from './model';

const KEY = 'look-prefs';
const listeners = new Set<() => void>();
let current: Prefs | null = null;

/** Разбор сохранённого значения: всё неизвестное заменяется значением по умолчанию (хранилище могли подправить руками). */
export function parsePrefs(raw: string | null): Prefs {
  try {
    const v = JSON.parse(raw ?? '{}') as Partial<Record<keyof Prefs, unknown>>;
    const mascot = isMascotChoice(v.mascot) ? v.mascot : DEFAULT_PREFS.mascot;
    return {
      look: LOOKS.find((l) => l === v.look) ?? DEFAULT_PREFS.look,
      season: v.season === 'auto' ? 'auto' : (SEASONS.find((s) => s === v.season) ?? DEFAULT_PREFS.season),
      fx: typeof v.fx === 'boolean' ? v.fx : DEFAULT_PREFS.fx,
      fest: typeof v.fest === 'boolean' ? v.fest : DEFAULT_PREFS.fest,
      mascotOn: typeof v.mascotOn === 'boolean' ? v.mascotOn : DEFAULT_PREFS.mascotOn,
      // маскота могли убрать из библиотеки — тогда снова «каждый день новый»
      mascot,
      pose: isPoseChoice(mascot, v.pose) ? v.pose : DEFAULT_PREFS.pose,
      eyesTheme: typeof v.eyesTheme === 'boolean' ? v.eyesTheme : DEFAULT_PREFS.eyesTheme,
    };
  } catch {
    return DEFAULT_PREFS;
  }
}

function read(): Prefs {
  if (current) return current;
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(KEY);
  } catch {
    // без хранилища выбор живёт до перезагрузки
  }
  current = parsePrefs(raw);
  return current;
}

/** Личные настройки вида на этом устройстве (тема, свой сезон, свои эффекты, праздничное оформление, маскот на фоне): удобство, не данные пользователя. */
export function setPrefs(patch: Partial<Prefs>): void {
  current = { ...read(), ...patch };
  try {
    localStorage.setItem(KEY, JSON.stringify(current));
  } catch {
    // без хранилища выбор живёт до перезагрузки
  }
  listeners.forEach((l) => l());
}

export function usePrefs(): Prefs {
  return useSyncExternalStore(
    (cb) => { listeners.add(cb); return () => { listeners.delete(cb); }; },
    read,
  );
}

/** Для тестов: забыть прочитанное. */
export function resetPrefsCache(): void {
  current = null;
}

export type { Look, Season };
