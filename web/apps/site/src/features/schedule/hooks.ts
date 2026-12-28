import { createSiteClient } from '@anime-hub/api/site';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useProfile } from '../session';
import { type IsoDay, type Scope, todayIn } from './model';

/** Расписание за окно дней (включительно): свои тайтлы или весь каталог; дни режет API по часовому поясу пользователя. */
export function useSchedule(from: IsoDay, to: IsoDay, scope: Scope = 'mine') {
  return useQuery({
    queryKey: ['schedule', scope, from, to],
    queryFn: async ({ signal }) => (await createSiteClient().GET('/v1/me/schedule', { params: { query: { from, to, scope } }, signal })).data!,
    staleTime: 60_000,
  });
}

/** Открытое расписание недели: одно на всех, время московское, вход не нужен. */
export function useOpenWeek() {
  return useQuery({
    queryKey: ['schedule', 'open'],
    staleTime: 5 * 60_000,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/schedule', { signal });
      if (!data) throw error ?? new Error('schedule');
      return data;
    },
  });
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
