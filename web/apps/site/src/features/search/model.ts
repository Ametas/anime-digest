import type { components } from '@anime-hub/api/site';

type SourceHit = components['schemas']['SourceHit'];
type SearchItem = components['schemas']['SearchItem'];
type SourceSearchPage = components['schemas']['SourceSearchPage'];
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
  /** id тайтла в каталоге, если он там уже есть: по нему открывается шторка записи. */
  titleId: number | null;
  /** Код источника и идентификатор у него: по ним открывается карточка источника, когда тайтла в каталоге ещё нет. */
  source: { code: string; externalId: string } | null;
  /** Франшиза каталога (в ней не меньше двух тайтлов): по ней склеивается выдача каталога. */
  franchiseId: number | null;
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
    titleId: hit.title_id ?? null,
    source: { code: hit.source, externalId: hit.external_id },
    franchiseId: null,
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
    titleId: item.id,
    source: null,
    franchiseId: item.franchise_id ?? null,
  };
}

/** Франшиза в результатах поиска: несколько тайтлов выдачи с одним ключом (или состав, который источник отдаёт только по запросу). */
export interface Group {
  key: string;
  name: string;
  /** Сколько тайтлов страницы вошло в группу. */
  titles: number;
  /** Сколько из них уже в дневнике. */
  inDiary: number;
  /** Тайтл, по которому у источника открывается состав. */
  source: string;
  externalId: string;
  /** Принадлежность к франшизе неизвестна, пока не запросишь состав. */
  lookup: boolean;
  /** Франшиза каталога (группа собрана из выдачи каталога): состав открывается по ней, а не у источника. */
  franchiseId: number | null;
  /** Лучший по виду участник группы: по нему рисуется обложка и подпись. */
  lead: Hit | null;
}

/** Группы страницы: группа с одним тайтлом и известной принадлежностью — просто тайтл, франшизой её не называем. */
export function toGroups(page: SourceSearchPage, hits: Hit[]): Group[] {
  return page.franchises.map((g) => ({
    key: `${g.source}:${g.group_key ?? g.external_id}`,
    name: g.name,
    titles: g.titles,
    inDiary: g.in_diary,
    source: g.source,
    externalId: g.external_id,
    lookup: g.lookup,
    franchiseId: null,
    lead: hits.find((h) => h.source?.code === g.source && h.source.externalId === g.external_id) ?? null,
  }));
}

/** Тип в порядке «главности»: ТВ-сериал раньше фильма, фильм раньше спешла (как у API при склейке по источнику). */
const RANK: Record<string, number> = { tv: 0, movie: 1, ona: 2, ova: 3, special: 4 };
const rankOf = (h: Hit) => RANK[h.kind ?? ''] ?? 9;

/** Выдача каталога по франшизам: тайтлы одной франшизы каталога сливаются в одну строку (по лучшему из них), остальные остаются как есть; порядок — по первому появлению. */
export function groupCatalogHits(hits: Hit[]): Group[] {
  const groups: Group[] = [];
  const byFranchise = new Map<number, Group>();
  for (const h of hits) {
    const existing = h.franchiseId != null ? byFranchise.get(h.franchiseId) : undefined;
    if (existing) {
      existing.titles += 1;
      existing.inDiary += h.inDiary ? 1 : 0;
      if (existing.lead && rankOf(h) < rankOf(existing.lead)) { existing.lead = h; existing.name = h.name; }
      continue;
    }
    const group: Group = { key: h.franchiseId != null ? `catalog:f${h.franchiseId}` : h.key, name: h.name, titles: 1, inDiary: h.inDiary ? 1 : 0, source: '', externalId: '', lookup: false, franchiseId: h.franchiseId, lead: h };
    groups.push(group);
    if (h.franchiseId != null) byFranchise.set(h.franchiseId, group);
  }
  return groups;
}

export const isFranchise = (g: Group) => g.titles > 1 || g.lookup;

/** Число для палитры обложки из строки: у одного результата цвет всегда один. */
export function seedOf(key: string): number {
  let h = 0;
  for (const ch of key) h = (h * 31 + ch.codePointAt(0)!) | 0;
  return Math.abs(h);
}
