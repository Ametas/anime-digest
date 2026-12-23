import type { components } from '@anime-hub/api/site';

/** Выбор администратора (`GET /v1/site/appearance`): праздник, сезон и разрешены ли эффекты. */
export type Appearance = components['schemas']['Appearance'];

export type Look = 'light' | 'night' | 'amoled';
export type Season = 'winter' | 'spring' | 'summer' | 'autumn';
export const LOOKS: readonly Look[] = ['light', 'night', 'amoled'];
export const SEASONS: readonly Season[] = ['winter', 'spring', 'summer', 'autumn'];

/** Личный выбор пользователя: хранится на устройстве и сильнее выбора администратора, кроме запрета эффектов. */
export interface Prefs {
  look: Look;
  /** `auto` — по выбору администратора или по дате. */
  season: Season | 'auto';
  fx: boolean;
  fest: boolean;
  /** Маскот на фоне (полупрозрачный контур в цвет акцента). */
  mascotOn: boolean;
  /** Какой: id из библиотеки контуров или `daily` — каждый день новый. */
  mascot: string;
  /** Поза выбранного маскота или `auto` — меняется в течение дня. */
  pose: string;
  /** Глаза маскота в цвет акцента темы, а не своего цвета. */
  eyesTheme: boolean;
}

export const DEFAULT_PREFS: Prefs = { look: 'amoled', season: 'auto', fx: true, fest: true, mascotOn: true, mascot: 'daily', pose: 'auto', eyesTheme: false };

export interface Holiday {
  key: string;
  /** Оформление нарисовано; у остальных — только заготовка (как в демо). */
  ready: boolean;
  /** Начало и конец окна: [месяц с нуля, день]. Окно может переходить через конец года. */
  from: readonly [number, number];
  to: readonly [number, number];
}

/** Праздники сайта; ключи те же, что принимает админская ручка. Названия и даты для показа — в переводах (`look.holiday.<key>`). */
export const HOLIDAYS: readonly Holiday[] = [
  { key: 'newyear', ready: true, from: [11, 1], to: [0, 14] },
  { key: 'defender', ready: false, from: [1, 20], to: [1, 23] },
  { key: 'women', ready: false, from: [2, 1], to: [2, 8] },
  { key: 'victory', ready: false, from: [4, 5], to: [4, 9] },
  { key: 'halloween', ready: false, from: [9, 24], to: [10, 1] },
];

export const holidayByKey = (key: string): Holiday | null => HOLIDAYS.find((h) => h.key === key) ?? null;

/** Сезон по дате: зима — декабрь–февраль, весна — март–май, лето — июнь–август, осень — остальное. */
export function seasonOf(now: Date): Season {
  const m = now.getMonth();
  return m === 11 || m < 2 ? 'winter' : m < 5 ? 'spring' : m < 8 ? 'summer' : 'autumn';
}

/** Праздник по календарю на дату (окно может перейти через конец года). */
export function holidayOn(now: Date): Holiday | null {
  const md = now.getMonth() * 100 + now.getDate();
  return (
    HOLIDAYS.find((h) => {
      const a = h.from[0] * 100 + h.from[1];
      const b = h.to[0] * 100 + h.to[1];
      return a <= b ? md >= a && md <= b : md >= a || md <= b;
    }) ?? null
  );
}

/** Праздник сайта сейчас: выбор администратора (`off`, `auto` по календарю или конкретный). */
export function holidayNow(admin: Pick<Appearance, 'holiday'> | undefined, now: Date): Holiday | null {
  const choice = admin?.holiday ?? 'auto';
  if (choice === 'off') return null;
  return choice === 'auto' ? holidayOn(now) : holidayByKey(choice);
}

/** Сезон: личный выбор → выбор администратора → дата. */
export function seasonNow(prefs: Pick<Prefs, 'season'>, admin: Pick<Appearance, 'season'> | undefined, now: Date): Season {
  if (prefs.season !== 'auto') return prefs.season;
  const forced = admin?.season;
  return forced && forced !== 'auto' && SEASONS.includes(forced as Season) ? (forced as Season) : seasonOf(now);
}

/** Эффекты идут, если их не запретил администратор, не выключил пользователь и система не просит «уменьшить движение». */
export function fxOn(prefs: Pick<Prefs, 'fx'>, admin: Pick<Appearance, 'fx'> | undefined, reducedMotion: boolean): boolean {
  return prefs.fx && admin?.fx !== false && !reducedMotion;
}

/** Праздничное оформление включено: сегодня праздник с готовым оформлением и пользователь не отключил его. */
export function festOn(prefs: Pick<Prefs, 'fest'>, admin: Pick<Appearance, 'holiday'> | undefined, now: Date): boolean {
  const h = holidayNow(admin, now);
  return Boolean(h?.ready && prefs.fest);
}

/** Сколько осталось до Нового года (1 января следующего года) от `now`. */
export function untilNewYear(now: Date): { year: number; days: number; hours: number; minutes: number; seconds: number } {
  const target = new Date(now.getFullYear() + 1, 0, 1);
  const ms = Math.max(0, target.getTime() - now.getTime());
  return { year: now.getFullYear() + 1, days: Math.floor(ms / 864e5), hours: Math.floor(ms / 36e5) % 24, minutes: Math.floor(ms / 6e4) % 60, seconds: Math.floor(ms / 1e3) % 60 };
}
