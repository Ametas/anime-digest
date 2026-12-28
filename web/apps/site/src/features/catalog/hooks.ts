import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { useNavigate } from 'react-router';
import type { Media } from '../media';
import { type Choice, selectionQuery } from './choice';
import { shelfPath } from './paths';

/** Полки меняются раз в несколько минут, а нужны на многих страницах. */
const STALE = 10 * 60_000;

/** Полки раздела: сезоны и жанры, у которых есть своя страница. Выключенной манги нет — тогда это ошибка, и ссылок на неё не рисуем. */
export function useShelves(media: Media) {
  return useQuery({
    queryKey: ['shelves', media],
    retry: false,
    staleTime: STALE,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/shelves', { signal, params: { query: { media } } });
      if (!data) throw error ?? new Error('shelves');
      return data;
    },
  });
}

/** Полка по адресу страницы (`anime/genre/fantasy`). */
export function useShelf(address: string, enabled = true) {
  return useQuery({
    queryKey: ['shelf', address],
    enabled,
    retry: (count, error) => !(error instanceof ApiError && error.status === 404) && count < 2,
    staleTime: STALE,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/shelf', { signal, params: { query: { address } } });
      if (!data) throw error ?? new Error('shelf');
      return data;
    },
  });
}

/** Подборка по жанрам и периоду; пока ничего не выбрано, не запрашивается. */
export function useSelection(media: Media, choice: Choice, enabled: boolean) {
  const query = { media, ...selectionQuery(choice) };
  return useQuery({
    queryKey: ['shelf', 'selection', query],
    enabled,
    staleTime: STALE,
    retry: (count, error) => !(error instanceof ApiError && error.status === 400) && count < 2,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/selection', { signal, params: { query } });
      if (!data) throw error ?? new Error('selection');
      return data;
    },
  });
}

/**
 * Франшизу находит номер; чужое слово после него меняем на настоящее, как у страницы тайтла. Данные передаём новому адресу: иначе страница
 * загружалась бы второй раз и мигала.
 */
export function useRealAddress(media: Media, address: string, shelf: ReturnType<typeof useShelf>['data']) {
  const client = useQueryClient();
  const navigate = useNavigate();
  useEffect(() => {
    if (shelf?.kind !== 'franchise' || !shelf.slug) return;
    const real = shelfPath(media, 'franchise', shelf.slug);
    if (real === `/${address}`) return;
    client.setQueryData(['shelf', real.slice(1)], shelf);
    navigate(real, { replace: true });
  }, [media, address, shelf, client, navigate]);
}
