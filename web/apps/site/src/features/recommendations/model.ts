import type { components } from '@anime-hub/api/site';

export type Recommendation = components['schemas']['Recommendation'];
export type Facets = components['schemas']['Facets'];

/** Сколько карточек грузим за раз (API отдаёт до 50, смещение до 500). */
export const PAGE = 20;
export const MAX_OFFSET = 500;

/** Выбранные фильтры. Год — пустая строка «любой»; побочные истории `null` — как в настройке дневника. */
export interface Filters {
  yearFrom: string;
  yearTo: string;
  kinds: string[];
  genres: number[];
  side: boolean | null;
  prequels: boolean;
  planned: boolean;
}

export const EMPTY: Filters = { yearFrom: '', yearTo: '', kinds: [], genres: [], side: null, prequels: true, planned: true };

/** Параметры запроса: списки через запятую, пустое не передаётся. `side` — уже с учётом настройки дневника. */
export function toQuery(f: Filters, side: boolean) {
  return {
    year_from: f.yearFrom ? Number(f.yearFrom) : undefined,
    year_to: f.yearTo ? Number(f.yearTo) : undefined,
    kinds: f.kinds.length ? f.kinds.join(',') : undefined,
    genres: f.genres.length ? f.genres.join(',') : undefined,
    include_side: side,
    include_prequels: f.prequels,
    include_planned: f.planned,
  };
}

/** Фильтры, которые можно ослабить, когда подходящее закончилось: год, вид, жанры (переключатели правил — отдельно). */
export const narrowed = (f: Filters) => f.yearFrom !== '' || f.yearTo !== '' || f.kinds.length > 0 || f.genres.length > 0;

/** Годы от новых к старым для списков «от» и «до». */
export function years(facets: Facets | undefined): number[] {
  if (facets?.year_min == null || facets.year_max == null) return [];
  return Array.from({ length: facets.year_max - facets.year_min + 1 }, (_, i) => facets.year_max! - i);
}
