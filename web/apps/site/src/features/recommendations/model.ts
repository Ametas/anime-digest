import type { components } from '@anime-hub/api/site';

export type Recommendation = components['schemas']['Recommendation'];
export type Facets = components['schemas']['Facets'];
export type TagOption = components['schemas']['TagOption'];
export type Taste = components['schemas']['TasteSummary'];
export type Mood = components['schemas']['Mood'];

/** Сколько карточек грузим за раз (API отдаёт до 50, смещение до 500). */
export const PAGE = 20;
export const MAX_OFFSET = 500;

/** Выбранные фильтры. Год — пустая строка «любой»; побочные истории `null` — как в настройке дневника. */
export interface Filters {
  yearFrom: string;
  yearTo: string;
  kinds: string[];
  genres: number[];
  /** Теги каталога: нужные, исключённые и диапазон уровня («низкий» — 0–1, «высокий» — 2–3) по ключу тега. */
  tags: string[];
  tagsNot: string[];
  levels: Record<string, 'low' | 'high'>;
  /** Настроение: сдвигает порядок по тегам-уровням, выдачу не сужает. */
  moods: Mood[];
  side: boolean | null;
  prequels: boolean;
  planned: boolean;
}

export const EMPTY: Filters = { yearFrom: '', yearTo: '', kinds: [], genres: [], tags: [], tagsNot: [], levels: {}, moods: [], side: null, prequels: true, planned: true };

/** Параметры запроса: списки через запятую, пустое не передаётся. `side` — уже с учётом настройки дневника. */
export function toQuery(f: Filters, side: boolean) {
  return {
    year_from: f.yearFrom ? Number(f.yearFrom) : undefined,
    year_to: f.yearTo ? Number(f.yearTo) : undefined,
    kinds: f.kinds.length ? f.kinds.join(',') : undefined,
    genres: f.genres.length ? f.genres.join(',') : undefined,
    tags: f.tags.length ? f.tags.join(',') : undefined,
    tags_not: f.tagsNot.length ? f.tagsNot.join(',') : undefined,
    levels: levelsParam(f.levels),
    moods: f.moods.length ? f.moods.join(',') : undefined,
    include_side: side,
    include_prequels: f.prequels,
    include_planned: f.planned,
  };
}

/** Диапазоны уровней для запроса: `fanservice:2-3,darkness:0-1`. */
const levelsParam = (levels: Filters['levels']) => {
  const parts = Object.entries(levels).map(([tag, v]) => `${tag}:${v === 'low' ? '0-1' : '2-3'}`);
  return parts.length ? parts.join(',') : undefined;
};

/** Сколько настроений можно включить сразу и какие исключают друг друга: подсказка интерфейса, проверяет API. */
const MAX_MOODS = 3;
const OPPOSITE: Partial<Record<Mood, Mood>> = { light: 'dark', dark: 'light' };

/** Переключить настроение: противоположное выключается, сверх предела уходит самое раннее. */
export function toggleMood(moods: Mood[], m: Mood): Mood[] {
  if (moods.includes(m)) return moods.filter((x) => x !== m);
  return [...moods.filter((x) => x !== OPPOSITE[m]), m].slice(-MAX_MOODS);
}

/** Задан ли хотя бы один фильтр по тегам. */
export const tagged = (f: Filters) => f.tags.length > 0 || f.tagsNot.length > 0 || Object.keys(f.levels).length > 0;

/** Фильтры, которые можно ослабить, когда подходящее закончилось: год, вид, жанры, теги (переключатели правил — отдельно). */
export const narrowed = (f: Filters) => f.yearFrom !== '' || f.yearTo !== '' || f.kinds.length > 0 || f.genres.length > 0 || tagged(f);

/** Годы от новых к старым для списков «от» и «до». */
export function years(facets: Facets | undefined): number[] {
  if (facets?.year_min == null || facets.year_max == null) return [];
  return Array.from({ length: facets.year_max - facets.year_min + 1 }, (_, i) => facets.year_max! - i);
}
