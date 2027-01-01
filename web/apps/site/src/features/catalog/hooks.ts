import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { keepPreviousData, queryOptions, useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/react-query';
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

/** Запрос полки по адресу страницы (`anime/genre/fantasy`): им же раздел загружается заранее, когда на его ссылку навелись. */
export function shelfQuery(address: string) {
  return queryOptions({
    queryKey: ['shelf', address],
    retry: (count, error) => !(error instanceof ApiError && error.status === 404) && count < 2,
    staleTime: STALE,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/shelf', { signal, params: { query: { address } } });
      if (!data) throw error ?? new Error('shelf');
      return data;
    },
  });
}

export const useShelf = (address: string, enabled = true) => useQuery({ ...shelfQuery(address), enabled });

async function fetchSelection(media: Media, choice: Choice, offset: number, signal: AbortSignal) {
  const { data, error } = await createSiteClient().GET('/v1/public/selection', { signal, params: { query: { media, offset, ...selectionQuery(choice) } } });
  if (!data) throw error ?? new Error('selection');
  return data;
}

/** Подборка по жанрам и периоду; пока ничего не выбрано, не запрашивается. */
export function useSelection(media: Media, choice: Choice, enabled: boolean) {
  return useQuery({
    queryKey: ['shelf', 'selection', media, selectionQuery(choice)],
    enabled,
    staleTime: STALE,
    retry: (count, error) => !(error instanceof ApiError && error.status === 400) && count < 2,
    queryFn: ({ signal }) => fetchSelection(media, choice, 0, signal),
  });
}

/** Откуда продолжать список; показано всё — `null`. */
const nextOffset = (last: { items: unknown[]; total: number }, _: unknown, offset: number) => (last.items.length > 0 && offset + last.items.length < last.total ? offset + last.items.length : null);

/**
 * Продолжение списка с места `start`: запрашивается только кнопкой. Догруженное остаётся в кеше, поэтому возврат со страницы тайтла показывает его снова.
 */
export function useMore(media: Media, choice: Choice, start: number) {
  return useInfiniteQuery({
    queryKey: ['shelf', 'more', media, selectionQuery(choice), start],
    enabled: false,
    staleTime: STALE,
    initialPageParam: start,
    queryFn: ({ signal, pageParam }) => fetchSelection(media, choice, pageParam, signal),
    getNextPageParam: nextOffset,
  });
}

/** Каталог вошедшего: страницы той же подборки со статусами дневника. Ключ — среди поиска: добавление в дневник обновляет его вместе с результатами. */
export function useOwnSelection(media: Media, choice: Choice, enabled: boolean) {
  return useInfiniteQuery({
    queryKey: ['search', 'selection', media, selectionQuery(choice)],
    enabled,
    staleTime: STALE,
    initialPageParam: 0,
    placeholderData: keepPreviousData,
    queryFn: async ({ signal, pageParam }) => (await createSiteClient().GET('/v1/catalog/selection', { signal, params: { query: { media, offset: pageParam, ...selectionQuery(choice) } } })).data!,
    getNextPageParam: nextOffset,
  });
}

/** Короче этого поиск не идёт: API ответит 400, а гостю показываем популярное. */
export const PUBLIC_SEARCH_MIN = 2;

/** Поиск по всему разделу без входа (только база, без внешних источников; лимит по IP и кеш — на стороне API).
 *  Пока ответ на новую строку не пришёл, показывается прежний (`keepPreviousData`), чтобы карточки не мигали скелетоном на каждой букве. */
export function usePublicSearch(media: Media, query: string) {
  const q = query.trim();
  return useQuery({
    queryKey: ['public-search', media, q.toLowerCase()],
    enabled: q.length >= PUBLIC_SEARCH_MIN,
    retry: false,
    staleTime: 10 * 60_000,
    placeholderData: keepPreviousData,
    queryFn: async ({ signal }) => {
      const { data, error } = await createSiteClient().GET('/v1/public/titles/search', { params: { query: { q, media } }, signal });
      if (!data) throw error ?? new Error('search');
      return data.items;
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
    if (!shelf?.slug || (shelf.kind !== 'franchise' && shelf.kind !== 'like')) return;
    const real = shelfPath(media, shelf.kind, shelf.slug);
    if (real === `/${address}`) return;
    client.setQueryData(['shelf', real.slice(1)], shelf);
    navigate(real, { replace: true });
  }, [media, address, shelf, client, navigate]);
}
