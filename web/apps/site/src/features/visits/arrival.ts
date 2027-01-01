import { takeMove } from '../language';

/** Откуда пришли: адрес сайта-источника и метка из ссылки (`?from=channel-news`, общепринятое `utm_source`). */
export interface Arrival {
  referrer?: string;
  from?: string;
}

const TAGS = ['from', 'utm_source'];
const NOISE = ['utm_medium', 'utm_campaign', 'utm_content', 'utm_term'];

let arrival: Arrival = {};
let counted = false;

/**
 * Запоминает источник и убирает метки из адреса: иначе человек поделится ссылкой с чужой меткой. Вызывается до запуска приложения, пока адрес
 * не тронул маршрутизатор. `fallback` — метка, если в ссылке своей нет.
 */
export function readArrival(fallback?: string): void {
  counted = takeMove();
  const url = new URL(window.location.href);
  const from = TAGS.map((name) => url.searchParams.get(name)).find(Boolean) ?? fallback;
  arrival = { ...(document.referrer ? { referrer: document.referrer } : {}), ...(from ? { from } : {}) };
  const before = url.search;
  [...TAGS, ...NOISE].forEach((name) => url.searchParams.delete(name));
  if (url.search !== before) window.history.replaceState(window.history.state, '', url);
}

/** Источник нужен только первому отчёту: дальше визит уже начат. */
export function takeArrival(): Arrival {
  const taken = arrival;
  arrival = {};
  return taken;
}

/** Первую страницу уже посчитали: её открыла смена языка, а не человек. */
export function takeCounted(): boolean {
  const taken = counted;
  counted = false;
  return taken;
}
