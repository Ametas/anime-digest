import type { components } from '@anime-hub/api/admin';
import { keepPreviousData, useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';

export type Report = components['schemas']['VisitReport'];
export type VisitRow = components['schemas']['VisitRow'];
export type Audience = 'guest' | 'user';

/** Общие отборы экрана: одни и те же у сводки и у журнала. */
export interface Filters {
  days: number;
  /** Пусто — все. */
  who?: Audience;
  staff: boolean;
}

const VISITS = ['admin', 'visits'] as const;

/** Сводка за период. Пока грузится новый отбор, на экране остаётся прошлый: графики не прыгают. */
export function useReport(filters: Filters) {
  return useQuery({
    queryKey: [...VISITS, 'report', filters],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/visits/report', { params: { query: filters }, signal })).data!,
    placeholderData: keepPreviousData,
    refetchInterval: 60_000,
  });
}

/** Журнал визитов страницами; `person` — Telegram id, если смотрим одного человека. */
export function useJournal(filters: Filters, person: number | null) {
  return useInfiniteQuery({
    queryKey: [...VISITS, 'journal', filters, person],
    queryFn: async ({ pageParam, signal }) => {
      const query = { ...filters, ...(person === null ? {} : { telegram_id: person }), ...(pageParam === null ? {} : { before: pageParam }) };
      return (await adminApi.GET('/v1/admin/visits', { params: { query }, signal })).data!;
    },
    initialPageParam: null as number | null,
    getNextPageParam: (last) => last.next ?? null,
  });
}

export function useVisit(id: number | null) {
  return useQuery({
    queryKey: [...VISITS, 'visit', id],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/visits/{id}', { params: { path: { id: id! } }, signal })).data!,
    enabled: id !== null,
  });
}
