import { useProviders } from '../catalog';
import { type ChannelSchedule, type EditorialPost, needs, type Rubric, useDigest, useSchedule, useWholeHistory } from '../editorial';
import { useOverview } from '../overview';
import type { Counts } from '../../shared/sections';

/** Рубрики обоих каналов, которым нужен владелец. Канал на паузе ничего не ждёт. */
function rubricsInNeed(schedules: readonly (ChannelSchedule | undefined)[]) {
  return schedules.flatMap((s) => (s ? s.plan.rubrics.map((r) => ({ rubric: r.rubric, lack: needs(r, s.outlook.find((o) => o.rubric === r.rubric)) })) : []))
    .filter(({ lack }) => lack.proposed > 0 || (lack.scheduled && (lack.model || (lack.topics && lack.why !== 'searching'))));
}

const useSchedules = () => [useSchedule('anime').data, useSchedule('manga').data] as const;

/** Числа в меню: лёгкие запросы, потому что меню открыто всегда. */
export function useCounts(): Counts {
  const schedules = useSchedules();
  const digest = useDigest().data;
  const overview = useOverview().data;
  const waiting = schedules.flatMap((s) => s?.outlook ?? []).filter((o) => o.today === 'waiting').length;
  return {
    posts: waiting + Number(digest?.daily_state === 'waiting'),
    rubrics: rubricsInNeed(schedules).length,
    quarantine: overview?.open_quarantine ?? 0,
  };
}

export type Task =
  | { kind: 'post'; key: string; post: EditorialPost }
  | { kind: 'topics' | 'noTopics' | 'noModel'; key: string; rubric: Rubric; count: number }
  | { kind: 'quarantine'; key: string; count: number }
  | { kind: 'provider'; key: string; name: string };

/** Всё, что ждёт решения владельца, от срочного к терпящему. `tasks` нет — ещё грузится; `partial` — часть данных не пришла, и список неполон. */
export function useAttention(): { tasks?: Task[]; partial: boolean } {
  const [anime, manga] = [useSchedule('anime'), useSchedule('manga')];
  const history = useWholeHistory(true);
  const overview = useOverview();
  const providers = useProviders();
  const all = [anime, manga, history, overview, providers];
  if (all.some((q) => q.isPending)) return { partial: false };
  const quarantine = overview.data?.open_quarantine ?? 0;
  const tasks: Task[] = [
    ...(history.data ?? []).filter((p) => p.publishable && !p.test && p.state === 'waiting').map((post) => ({ kind: 'post' as const, key: `post-${post.rubric}-${post.id}-${post.revision}`, post })),
    ...rubricsInNeed([anime.data, manga.data]).map(({ rubric, lack }) => ({
      kind: lack.proposed > 0 ? 'topics' as const : lack.model ? 'noModel' as const : 'noTopics' as const, key: `rubric-${rubric}`, rubric, count: lack.proposed,
    })),
    ...(providers.data?.providers ?? []).filter((p) => p.enabled && p.health?.breaker === 'open').map((p) => ({ kind: 'provider' as const, key: `provider-${p.provider}`, name: p.provider })),
    ...(quarantine > 0 ? [{ kind: 'quarantine' as const, key: 'quarantine', count: quarantine }] : []),
  ];
  return { tasks, partial: all.some((q) => q.isError) };
}
