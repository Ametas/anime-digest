import type { components } from '@anime-hub/api/site';

export type Status = components['schemas']['Status'];
export type ListView = components['schemas']['ListView'];
export type Entry = components['schemas']['Entry'];
export type GroupedItem = components['schemas']['GroupedItem'];
export type DiarySettings = components['schemas']['DiarySettings'];

/** Порядок вкладок статусов. Названия — в переводах (`diary.status.*`). */
export const STATUSES: readonly Status[] = ['watching', 'planned', 'completed', 'on_hold', 'dropped'];

export const SORTS = ['recent', 'name'] as const;

/** Вкладка «Все» не статус: в виде списка она хранится как `null`. */
export const ALL = 'all';

/** Всего серий (у манги — глав); `null` — пока неизвестно (идущий сериал, выходящая манга). */
export function episodesTotal(entry: Entry): number | null {
  const { manga, episodes_total } = entry.title;
  return (manga ? manga.chapters_total : episodes_total) ?? null;
}

/** Сколько глав или томов можно отметить: у закончившейся манги — сколько их есть, у анонса ни одной, а у выходящей предела нет (источник числа не знает). */
function mangaLimit(status: string, total: number | null | undefined): number {
  if (status === 'anons') return 0;
  return (status === 'released' || status === 'discontinued') && total ? total : Infinity;
}

/** Предел для томов (главы — `maxProgress`). */
export function maxVolumes(entry: Entry): number {
  return Math.max(entry.progress_volumes ?? 0, mangaLimit(entry.title.release_status, entry.title.manga?.volumes_total));
}

/**
 * Серия, до которой можно дойти: подсказка для интерфейса, решает API (тот же порядок, что у `TitleFacts::ceiling`). Идущий тайтл (и анонс) —
 * не дальше вышедших серий, вышедший целиком — общее число серий. Невышедшую серию не посмотреть: такие кнопки не нажимаются.
 * Прогресс не уменьшается, даже если данные источника отстали.
 */
export function maxProgress(entry: Entry): number {
  const { episodes_aired, episodes_total, release_status: status, manga } = entry.title;
  if (manga) return Math.max(entry.progress, mangaLimit(status, manga.chapters_total));
  const aired = Math.max(0, episodes_aired);
  const total = episodes_total && episodes_total > 0 ? episodes_total : null;
  let ceiling: number;
  if (status === 'anons') ceiling = aired;
  else if (status === 'ongoing') ceiling = total !== null && aired > 0 ? Math.min(total, aired) : aired;
  else ceiling = total ?? aired;
  return Math.max(entry.progress, ceiling);
}

/** Сколько серий показывать в выборе: все, если число известно, иначе вышедшие. Нажимаются только до `maxProgress`. */
export function shownEpisodes(entry: Entry): number {
  return Math.max(maxProgress(entry), entry.title.episodes_total ?? 0);
}

/** Строка списка: ровно одно из `entry` / `franchise`. */
export function rowKey(item: GroupedItem): string {
  return item.franchise ? `f${item.franchise.id}` : `e${item.entry?.title.id ?? 'x'}`;
}

export type ViewMode = 'covers' | 'list';
export const MODES = ['covers', 'list'] as const satisfies readonly ViewMode[];
/** Ключ, под которым вид помнит устройство. */
export const MODE_KEY = 'diary-mode';

/** Доля просмотренного, 0..100: у завершённой записи всегда 100, у записи без известного числа серий — 0. */
export function percent(entry: Entry): number {
  if (entry.status === 'completed') return 100;
  const total = episodesTotal(entry);
  return total ? Math.min(100, Math.round((entry.progress / total) * 100)) : 0;
}

/** Первая буква названия для нарисованной обложки. */
export function glyphOf(name: string): string {
  return [...name.trim()][0]?.toUpperCase() ?? '·';
}

/** Сколько у тайтла всего серий, а у манги — глав; `null` — неизвестно. */
export function totalOf(title: Entry['title']): number | null {
  return (title.manga ? title.manga.chapters_total : title.episodes_total) ?? null;
}

/** Доля просмотренного, 0…100; без числа серий — 0. */
export function shareOf(progress: number, total: number | null): number {
  return total ? Math.max(0, Math.min(100, Math.round((progress / total) * 100))) : 0;
}
