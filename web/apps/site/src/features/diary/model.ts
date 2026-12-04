import type { components } from '@anime-hub/api/site';

export type Status = components['schemas']['Status'];
export type ListView = components['schemas']['ListView'];
export type Entry = components['schemas']['Entry'];
export type GroupedItem = components['schemas']['GroupedItem'];

/** Порядок вкладок статусов. Названия — в переводах (`diary.status.*`). */
export const STATUSES: readonly Status[] = ['watching', 'planned', 'completed', 'on_hold', 'dropped'];

export const SORTS = ['recent', 'name'] as const;

/** Вкладка «Все» не статус: в виде списка она хранится как `null`. */
export const ALL = 'all';

/** Всего серий: пока неизвестно (идущий сериал), показываем вышедшие. */
export function episodesTotal(entry: Entry): number | null {
  return entry.title.episodes_total ?? null;
}

/** Серия, до которой можно дойти кнопкой «+1»: не дальше вышедших (или всех, если их число известно). */
export function maxProgress(entry: Entry): number {
  const { episodes_aired: aired, episodes_total: total } = entry.title;
  return Math.max(entry.progress, total ?? aired);
}

/** Строка списка: ровно одно из `entry` / `franchise`. */
export function rowKey(item: GroupedItem): string {
  return item.franchise ? `f${item.franchise.id}` : `e${item.entry?.title.id ?? 'x'}`;
}
