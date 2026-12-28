import type { components } from '@anime-hub/api/site';
import type { Period } from '@anime-hub/ui';
import { type Media, MEDIA_PARAM, mediaQuery } from '../media/model';
import { catalogPath, OWN_CATALOG, shelfPath } from './paths';

type Shelves = components['schemas']['Shelves'];

/** Что выбрано в каталоге: жанры (слова адресов, нужны все сразу) и период выхода. */
export interface Choice {
  genres: readonly string[];
  period: Period | null;
}

export const NOTHING: Choice = { genres: [], period: null };

export const isEmpty = (c: Choice) => c.genres.length === 0 && c.period === null;

/** Слова сезонов в адресе, по порядку четвертей. Сезон для выбора — три месяца; его точные границы знает API. */
const SEASONS = ['winter', 'spring', 'summer', 'fall'];

function seasonMonths(slug: string): Period | null {
  const [word = '', year = ''] = slug.split('-');
  const first = SEASONS.indexOf(word) * 3 + 1;
  if (first < 1 || !/^\d{4}$/.test(year)) return null;
  const month = (n: number) => `${year}-${String(n).padStart(2, '0')}`;
  return { from: month(first), to: month(first + 2) };
}

/** Номер четверти, если период — ровно она: у аниме это сезон. */
export function quarterOf({ from, to }: Period) {
  const first = Number(from.slice(5));
  return from.slice(0, 4) === to.slice(0, 4) && first % 3 === 1 && Number(to.slice(5)) === first + 2 ? (first - 1) / 3 : null;
}

const parsePeriod = (raw: string): Period | null => {
  const [, from, to] = /^(\d{4}-\d{2})\.\.(\d{4}-\d{2})$/.exec(raw) ?? [];
  return from && to ? { from, to } : null;
};

/** Условия, которые API примет в подборке. */
export const selectionQuery = ({ genres, period }: Choice) => ({ genres: genres.join(','), period: period ? `${period.from}..${period.to}` : '' });

/** Выбор по адресу страницы: сезон и жанр — это тоже условия, просто со своей страницей. */
export function choiceOf(address: string, search: URLSearchParams): Choice {
  const [, kind, slug = ''] = address.split('/');
  if (kind === 'genre') return { genres: [slug], period: null };
  if (kind === 'season') return { genres: [], period: seasonMonths(slug) };
  return { genres: (search.get('genres') ?? '').split(',').filter(Boolean), period: parsePeriod(search.get('period') ?? '') };
}

function withQuery(path: string, params: Record<string, string>) {
  const query = Object.entries(params).filter(([, v]) => v).map(([k, v]) => `${k}=${v}`).join('&');
  return query ? `${path}?${query}` : path;
}

/** Адрес выбора. Один жанр или один сезон открываем их страницей, если она есть; остальное — условия в адресе раздела, чтобы ссылкой можно было поделиться. */
export function choicePath(media: Media, choice: Choice, known: Shelves): string {
  const { genres, period } = choice;
  if (genres.length === 1 && !period) return shelfPath(media, 'genre', genres[0]!);
  const quarter = period && quarterOf(period);
  const season = quarter == null ? '' : `${SEASONS[quarter]}-${period!.from.slice(0, 4)}`;
  if (genres.length === 0 && known.seasons.some((s) => s.slug === season)) return shelfPath(media, 'season', season);
  return withQuery(catalogPath(media), selectionQuery(choice));
}

/** Адрес того же выбора в каталоге вошедшего: один экран на оба раздела. */
export const ownPath = (media: Media, choice: Choice) => withQuery(OWN_CATALOG, { [MEDIA_PARAM]: mediaQuery(media) ?? '', ...selectionQuery(choice) });
