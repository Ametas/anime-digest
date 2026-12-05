import { useInfiniteQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';

export const PAYMENT_STATUSES = ['all', 'paid', 'refunded', 'failed'] as const;
export type PaymentStatus = (typeof PAYMENT_STATUSES)[number];

/** Платежи страницами по 25 с фильтрами по статусу, аномалиям и поиском (Telegram id плательщика или начало id платежа Telegram). */
export function usePayments(q: string, status: PaymentStatus, anomaly: boolean) {
  return useInfiniteQuery({
    queryKey: ['admin', 'payments', q, status, anomaly],
    initialPageParam: undefined as number | undefined,
    queryFn: async ({ pageParam }) =>
      (await adminApi.GET('/v1/admin/payments', { params: { query: { q: q || undefined, status, anomaly: anomaly || undefined, after: pageParam, limit: 25 } } })).data!,
    getNextPageParam: (last) => last.next_after ?? undefined,
  });
}
