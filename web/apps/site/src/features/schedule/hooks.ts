import { createSiteClient } from '@anime-hub/api/site';
import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query';
import { useProfile } from '../session';
import { addDays, type IsoDay, OPEN_ZONE, type Scope, todayIn, weekStart } from './model';

/** Расписание за окно дней (включительно): свои тайтлы или весь каталог; дни режет API по часовому поясу пользователя. */
export function useSchedule(from: IsoDay, to: IsoDay, scope: Scope = 'mine', enabled = true) {
  return useQuery({
    queryKey: ['schedule', scope, from, to],
    enabled,
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/schedule', { params: { query: { from, to, scope } }, signal })).data!,
    staleTime: 60_000,
  });
}

/** Запрос открытой недели; без `from` — текущей по московскому времени. */
export function openWeekQuery(from: IsoDay = weekStart(todayIn(OPEN_ZONE))) {
  return queryOptions({
    queryKey: ['schedule', 'open', from],
    staleTime: 5 * 60_000,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/schedule', { signal, params: { query: { from } } });
      if (!data) throw error ?? new Error('schedule');
      return data;
    },
  });
}

/**
 * Неделя для экрана: у вошедшего — свои тайтлы или весь каталог, у гостя (`open`) — открытое расписание каталога по московскому времени. `first` и `last` —
 * крайние недели, открытые гостю.
 */
export function useWeek(from: IsoDay, scope: Scope, open: boolean) {
  const own = useSchedule(from, addDays(from, 6), scope, !open);
  const common = useQuery({ ...openWeekQuery(from), enabled: open });
  const { isPending, isError } = open ? common : own;
  return { isPending, isError, data: open ? common.data?.schedule : own.data, first: common.data?.first, last: common.data?.last };
}

/** Пояс пользователя и его «сегодня»; пока профиль не пришёл — `null` (без профиля день не определить: пояс браузера мог бы дать чужой день). */
export function useToday(): { timeZone: string; today: IsoDay } | null {
  const profile = useProfile();
  return profile.data ? { timeZone: profile.data.timezone, today: todayIn(profile.data.timezone) } : null;
}

/** После действия с записью (отметка серии, добавление) расписание берётся заново: в строках статус и прогресс. */
export function useRefreshSchedule(): () => Promise<void> {
  const queryClient = useQueryClient();
  return () => queryClient.invalidateQueries({ queryKey: ['schedule'] });
}
