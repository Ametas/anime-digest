import type { components } from '@anime-hub/api/admin';

type Schema = components['schemas'];
export type ChannelSchedule = Schema['ChannelSchedule'];
export type SchedulePlan = Schema['SchedulePlan'];
export type RubricPlan = Schema['RubricPlan'];
export type RubricOutlook = Schema['RubricOutlook'];
type Rubric = Schema['EditorialRubric'];

/** Дни по ISO: 1 — понедельник. 2024-01-01 — понедельник, подпись дня берём из даты через `Intl`. */
export const WEEK = [1, 2, 3, 4, 5, 6, 7].map((iso) => ({ iso, date: `2024-01-0${iso}` }));

/** Ближе друг к другу посты сливаются в один шум. */
const CLOSE = 45;

export const isoDay = (date: string) => new Date(`${date}T00:00:00Z`).getUTCDay() || 7;

/** «19:05» из минут от полуночи и обратно; `null` — время введено не до конца. */
export const toClock = (minute: number) => `${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`;
export function fromClock(text: string): number | null {
  const m = /^(\d\d):(\d\d)/.exec(text);
  return m ? Number(m[1]) * 60 + Number(m[2]) : null;
}

const active = (p?: { mode: string } | null) => p != null && p.mode !== 'manual';

/** Даты этой недели по дням ISO: понедельник, вторник… */
export function weekDates(today: string): string[] {
  const start = Date.parse(`${today}T00:00:00Z`) - (isoDay(today) - 1) * 86_400_000;
  return WEEK.map((_, i) => new Date(start + i * 86_400_000).toISOString().slice(0, 10));
}

/** Рубрики дня по времени выхода, вместе с выключенными. */
export const onDay = (plan: SchedulePlan, day: number) =>
  plan.rubrics.filter((r) => r.weekdays.includes(day)).sort((a, b) => a.publish_minute - b.publish_minute || a.rubric.localeCompare(b.rubric));

/** Сколько публикаций выйдет в день: дайджест и включённые рубрики. */
export const dayLoad = (plan: SchedulePlan, day: number) => Number(active(plan.digest)) + onDay(plan, day).filter(active).length;
export const weekLoad = (plan: SchedulePlan) => WEEK.map(({ iso }) => dayLoad(plan, iso));

/** Что выходит в канале сегодня, по времени: дайджест и включённые рубрики. На паузе не выходит ничего. */
export function todaySlots({ plan, today, outlook }: ChannelSchedule): { code: Rubric | 'digest'; minute: number; state: string | null }[] {
  if (paused(plan, today)) return [];
  return [
    ...(plan.digest && active(plan.digest) ? [{ code: 'digest' as const, minute: plan.digest.publish_minute, state: null }] : []),
    ...onDay(plan, isoDay(today)).filter(active).map((r) => ({ code: r.rubric, minute: r.publish_minute, state: outlook.find((o) => o.rubric === r.rubric)?.today ?? null })),
  ].sort((a, b) => a.minute - b.minute);
}

export const paused = (plan: SchedulePlan, today: string) => Boolean(plan.paused_until && plan.paused_until >= today);

/** Чего не хватает рубрике, чтобы выйти: модели, тем в запасе или решения владельца по предложенным. */
export function needs(r: RubricPlan, o?: RubricOutlook) {
  const proposed = r.topics_auto ? 0 : o?.proposed ?? 0;
  const scheduled = active(r) && r.weekdays.length > 0;
  return {
    scheduled,
    model: Boolean(o?.needs_model) && !r.model,
    /** Темы ждут решения владельца. */
    proposed,
    /** Без тем выпуску не из чего собраться. */
    topics: o?.stock === 0 && active(r) && Boolean(r.model),
    why: o?.search === 'queued' || o?.search === 'running' ? 'searching' as const
      : proposed > 0 ? 'decide' as const : ['model', 'source', 'stopped'].includes(o?.search ?? '') ? 'broken' as const : 'soon' as const,
  };
}

/** Соседи по дню, которые выходят почти одновременно с рубрикой. */
export function neighbours(plan: SchedulePlan, day: number, rubric: RubricPlan): (Rubric | 'digest')[] {
  if (!active(rubric)) return [];
  const near = (minute: number) => Math.abs(minute - rubric.publish_minute) < CLOSE;
  return [
    ...(plan.digest && active(plan.digest) && near(plan.digest.publish_minute) ? ['digest' as const] : []),
    ...onDay(plan, day).filter((r) => r.rubric !== rubric.rubric && active(r) && near(r.publish_minute)).map((r) => r.rubric),
  ];
}

export const patchRubric = (plan: SchedulePlan, rubric: Rubric, next: Partial<RubricPlan>): SchedulePlan =>
  ({ ...plan, rubrics: plan.rubrics.map((r) => (r.rubric === rubric ? { ...r, ...next } : r)) });

export function removeFrom(plan: SchedulePlan, rubric: Rubric, day: number): SchedulePlan {
  const now = plan.rubrics.find((r) => r.rubric === rubric);
  return now ? patchRubric(plan, rubric, { weekdays: now.weekdays.filter((d) => d !== day) }) : plan;
}

/** Ставит рубрику на день. Выключенная включается с одобрением: иначе она стояла бы в плане и не выходила. */
export function addTo(plan: SchedulePlan, rubric: Rubric, day: number): SchedulePlan {
  const now = plan.rubrics.find((r) => r.rubric === rubric);
  if (!now) return plan;
  return patchRubric(plan, rubric, {
    weekdays: [...new Set([...now.weekdays, day])].sort((a, b) => a - b),
    mode: active(now) ? now.mode : 'moderated',
  });
}

export const replace = (plan: SchedulePlan, was: Rubric, next: Rubric, day: number) => addTo(removeFrom(plan, was, day), next, day);

/** Переносит на другой день, режим не трогает. */
export function moveTo(plan: SchedulePlan, rubric: Rubric, from: number, to: number): SchedulePlan {
  const now = plan.rubrics.find((r) => r.rubric === rubric);
  if (!now) return plan;
  return patchRubric(plan, rubric, { weekdays: [...new Set([...now.weekdays.filter((d) => d !== from), to])].sort((a, b) => a - b) });
}

/** Стандартные дни и время; режимы, авторы и модели остаются. */
export const standard = (plan: SchedulePlan, outlook: RubricOutlook[]): SchedulePlan => ({
  ...plan,
  rubrics: plan.rubrics.map((r) => {
    const o = outlook.find((x) => x.rubric === r.rubric);
    return o ? { ...r, weekdays: o.standard_weekdays, publish_minute: o.standard_minute } : r;
  }),
});

export type LoadTone = 'normal' | 'warn' | 'bad';
/** До нормы — спокойно, чуть больше — предупреждение, на треть и больше — перегруз. */
export const loadTone = (value: number, norm: number): LoadTone => (value <= norm ? 'normal' : value < norm * 4 / 3 ? 'warn' : 'bad');
