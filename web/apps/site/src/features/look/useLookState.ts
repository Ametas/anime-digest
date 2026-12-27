import { useAppearance, prefersReducedMotion } from './hooks';
import { festOn, fxOn, holidayNow, type Holiday, type Look, type Season, seasonNow } from './model';
import { usePrefs } from './prefs';

export interface LookState {
  look: Look;
  season: Season;
  /** Сезонные эффекты идут. */
  fx: boolean;
  /** Праздничное оформление включено. */
  fest: boolean;
  /** Праздник сайта сейчас (даже если оформление у него ещё не нарисовано или отключено пользователем). */
  holiday: Holiday | null;
  /** Администратор запретил эффекты. */
  fxForbidden: boolean;
  reducedMotion: boolean;
}

/** Итоговый вид: личный выбор с устройства поверх выбора администратора из API и поверх даты. Единственное место, где эти источники сводятся. */
export function useLookState({ guest = false, now = new Date() }: { /** Страница входа: сессии нет. */ guest?: boolean; now?: Date } = {}): LookState {
  const prefs = usePrefs();
  const admin = useAppearance(guest).data;
  const reducedMotion = prefersReducedMotion();
  return {
    look: prefs.look,
    season: seasonNow(prefs, admin, now),
    fx: fxOn(prefs, admin, reducedMotion),
    fest: festOn(prefs, admin, now),
    holiday: holidayNow(admin, now),
    fxForbidden: admin?.fx === false,
    reducedMotion,
  };
}
