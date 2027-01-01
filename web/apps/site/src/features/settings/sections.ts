/** Разделы настроек в том порядке, в каком они стоят в списке. Код раздела — значение `?settings=`. */
export const SECTIONS = ['account', 'notify', 'look', 'diary', 'lang', 'privacy'] as const;
export type Section = (typeof SECTIONS)[number];

/** Экраны внутри разделов: отдельные только на телефоне, на широкой шторке это часть раздела. */
const INSIDE = { subs: 'notify', mascot: 'look' } as const satisfies Record<string, Section>;
type Inner = keyof typeof INSIDE;

/** Где человек в настройках; `root` — список разделов. */
export type Place = 'root' | Section | Inner;

const isInner = (v: string): v is Inner => Object.hasOwn(INSIDE, v);
const isSection = (v: string): v is Section => (SECTIONS as readonly string[]).includes(v);

/** Место по значению параметра; незнакомое (и прежнее `1`) — список разделов. */
export const placeOf = (raw: string | null): Place => (raw !== null && (isSection(raw) || isInner(raw)) ? raw : 'root');

/** На широкой шторке список всегда слева: вместо него открыт первый раздел, вложенный экран — внутри своего раздела. */
export const sectionOf = (place: Place): Section => (place === 'root' ? SECTIONS[0] : isInner(place) ? INSIDE[place] : place);

/** Куда ведёт «Назад», если в место пришли по ссылке. */
export const parentOf = (place: Place): Place => (isInner(place) ? INSIDE[place] : 'root');
