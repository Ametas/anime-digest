import type { components } from '@anime-hub/api/site';

type SourceHit = components['schemas']['SourceHit'];
type SearchItem = components['schemas']['SearchItem'];
export type Status = components['schemas']['Status'];

/** Строка поиска короче этого в API не уходит (контракт: 2..100 символов). */
export const MIN_QUERY = 2;
export const MAX_QUERY = 100;
/** Условное имя «источника» для поиска по своему каталогу, когда живых источников нет. */
export const CATALOG = 'catalog';

/** Как добавить результат в дневник: из источника (по внешнему идентификатору) или из каталога (по `title_id`). */
export type AddTarget = { kind: 'source'; source: string; externalId: string } | { kind: 'title'; id: number };

/** Результат поиска в одном виде для обоих источников данных: экран про оба варианта не знает. */
export interface Hit {
  key: string;
  name: string;
  /** Название на языке оригинала, если отличается от показанного. */
  original?: string;
  kind: string | null;
  year: number | null;
  episodes: number | null;
  image: string | null;
  inDiary: Status | null;
  canAdd: boolean;
  /** Причина отказа от источника (`store_on_add_disabled`, `no_creatable_id`). */
  reason: string | null;
  target: AddTarget;
}

export function fromSourceHit(hit: SourceHit): Hit {
  const original = hit.names.find((n) => n.kind === 'orig')?.name;
  return {
    key: `${hit.source}:${hit.external_id}`,
    name: hit.display_name,
    original: original && original !== hit.display_name ? original : undefined,
    kind: hit.kind ?? null,
    year: hit.year ?? null,
    episodes: hit.episodes_total ?? null,
    image: hit.image_url ?? null,
    inDiary: hit.in_diary ?? null,
    canAdd: hit.can_add,
    reason: hit.can_add_reason ?? null,
    target: { kind: 'source', source: hit.source, externalId: hit.external_id },
  };
}

export function fromCatalogItem(item: SearchItem): Hit {
  return {
    key: `title:${item.id}`,
    name: item.name,
    original: item.name_orig !== item.name ? item.name_orig : undefined,
    kind: item.kind ?? null,
    year: item.year ?? null,
    episodes: item.episodes_total ?? null,
    image: item.poster_url ?? null,
    inDiary: item.in_diary ?? null,
    canAdd: true,
    reason: null,
    target: { kind: 'title', id: item.id },
  };
}

/** Число для палитры обложки из строки: у одного результата цвет всегда один. */
export function seedOf(key: string): number {
  let h = 0;
  for (const ch of key) h = (h * 31 + ch.codePointAt(0)!) | 0;
  return Math.abs(h);
}
