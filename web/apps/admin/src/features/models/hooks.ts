import type { components } from '@anime-hub/api/admin';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { adminApi } from '../../api';

export type Connection = components['schemas']['Connection'];
export type Connections = components['schemas']['Connections'];
export type PutConnection = components['schemas']['PutConnection'];
export type ModelPrice = components['schemas']['ModelPrice'];
export type LlmUsage = components['schemas']['LlmUsage'];
export type LlmSpend = components['schemas']['LlmSpend'];

export const connectionsPath = '/v1/admin/arena/connections';
export const connectionsKey = ['admin', 'llm', 'connections'];
export const usageKey = ['admin', 'llm', 'usage'];

export function useConnections() {
  return useQuery({ queryKey: connectionsKey, queryFn: async ({ signal }) => (await adminApi.GET(connectionsPath, { signal })).data! });
}

/** Расходы за последние `days` дней. Пока грузится новый период, на экране остаётся прежний. */
export function useUsage(days: number) {
  return useQuery({
    queryKey: [...usageKey, days],
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/arena/usage', { params: { query: { days } }, signal })).data!,
    placeholderData: keepPreviousData,
  });
}
