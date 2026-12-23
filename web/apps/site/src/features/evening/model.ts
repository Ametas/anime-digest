import type { components } from '@anime-hub/api/site';
import { maxProgress } from '../diary';
import { isOut, type IsoDay, type ScheduleItem } from '../schedule';

type Entry = components['schemas']['Entry'];

/** Строка вечера: серия вышла сегодня, выйдет позже сегодня или осталась недосмотренной. */
export interface EveningRow {
  kind: 'out' | 'soon' | 'left';
  title: ScheduleItem['title'];
  /** Серия расписания; у недосмотренного — следующая по порядку. */
  episode: number;
  /** Время эфира сегодняшней серии; пусто — известен только день. */
  at: string | null;
  dub: boolean;
  status: ScheduleItem['status'];
  progress: number;
  /** Сколько вышедших серий не просмотрено. */
  behind: number;
}

export const LIMIT = 5;

/**
 * Что посмотреть вечером: сначала вышедшее сегодня, потом то, что ещё выйдет, потом недосмотренное из «Смотрю» (свежие записи первыми).
 * Тайтл встречается один раз; серии, которые уже отмечены, не показываем.
 */
export function evening(items: ScheduleItem[], watching: Entry[], today: IsoDay, now: Date): EveningRow[] {
  const rows = new Map<number, EveningRow>();
  for (const item of items) {
    const progress = item.progress ?? 0;
    const whole = Math.floor(item.episode);
    if (item.status && progress >= whole) continue;
    const out = item.kind === 'dub_ru' || isOut(item, today, today, now);
    const known = rows.get(item.title.id);
    if (known) {
      known.dub ||= item.kind === 'dub_ru';
      // вышедшая серия важнее той, что ещё выйдет, а из вышедших — последняя
      if (!out || (known.kind === 'out' && known.episode >= item.episode)) continue;
    }
    rows.set(item.title.id, {
      kind: out ? 'out' : 'soon',
      title: item.title,
      episode: item.episode,
      at: item.precision === 'exact' ? item.at : null,
      dub: known?.dub || item.kind === 'dub_ru',
      status: item.status,
      progress,
      behind: out ? whole - progress : 0,
    });
  }
  const left = watching
    .filter((e) => !rows.has(e.title.id) && maxProgress(e) > e.progress)
    .map((e): EveningRow => ({ kind: 'left', title: e.title, episode: e.progress + 1, at: null, dub: false, status: e.status, progress: e.progress, behind: maxProgress(e) - e.progress }));
  const day = [...rows.values()];
  return [...day.filter((r) => r.kind === 'out'), ...day.filter((r) => r.kind === 'soon'), ...left].slice(0, LIMIT);
}
