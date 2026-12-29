import type { components } from '@anime-hub/api/site';

export type Schedule = components['schemas']['Schedule'];
export type ScheduleItem = components['schemas']['ScheduleItem'];

/** Чьё расписание на экране: свои тайтлы («Смотрю» и подписки) или весь каталог. */
export const SCOPES = ['mine', 'catalog'] as const;
export type Scope = (typeof SCOPES)[number];

/** Пояс открытого расписания: оно одно на всех, и дни API режет по нему же (`schedule::public_zone`). */
export const openZone = () => (document.documentElement.lang === 'en' ? 'UTC' : 'Europe/Moscow');

/** Календарный день `YYYY-MM-DD` как строка: даты расписания приходят днями пользователя, и пояс браузера в них не участвует. */
export type IsoDay = string;

const MS_DAY = 86_400_000;
const parse = (day: IsoDay) => Date.parse(`${day}T00:00:00Z`);

export function addDays(day: IsoDay, n: number): IsoDay {
  return new Date(parse(day) + n * MS_DAY).toISOString().slice(0, 10);
}

/** Понедельник недели, в которую попадает день (неделя в расписании начинается с понедельника). */
export function weekStart(day: IsoDay): IsoDay {
  const weekday = new Date(parse(day)).getUTCDay(); // 0 — воскресенье
  return addDays(day, -((weekday + 6) % 7));
}

export const weekDays = (from: IsoDay): IsoDay[] => Array.from({ length: 7 }, (_, i) => addDays(from, i));

/** Сегодняшний календарный день в часовом поясе пользователя (из профиля), а не в поясе браузера. */
export function todayIn(timeZone: string, now: Date = new Date()): IsoDay {
  const parts = new Intl.DateTimeFormat('en-CA', { timeZone, year: 'numeric', month: '2-digit', day: '2-digit' }).formatToParts(now);
  const get = (type: string) => parts.find((p) => p.type === type)?.value ?? '';
  return `${get('year')}-${get('month')}-${get('day')}`;
}

/** Номер серии для показа: целый без хвоста (`4`), дробный как есть (`12.5`). */
export const episodeLabel = (episode: number): string => String(episode);

/** Серию можно отметить просмотренной, если запись в «Смотрю» и серия ещё не отмечена. Отмечается целая часть номера. */
export function canMark(item: Pick<ScheduleItem, 'status' | 'progress' | 'episode'>): boolean {
  return item.status === 'watching' && (item.progress ?? 0) < Math.floor(item.episode);
}

/** Вышла ли серия к моменту `now`. «Только день» без часов вышедшей не считаем, пока день не прошёл целиком: час неизвестен. */
export function isOut(item: ScheduleItem, day: IsoDay, today: IsoDay, now: Date = new Date()): boolean {
  if (item.precision !== 'exact') return day < today;
  return Date.parse(item.at) <= now.getTime();
}
