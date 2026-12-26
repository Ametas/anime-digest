import type { components } from '@anime-hub/api/site';
import { type Media, mediaOf } from '../media/model';

type SourceHit = components['schemas']['SourceHit'];
type SourceSearchPage = components['schemas']['SourceSearchPage'];
export type Status = components['schemas']['Status'];

/** Строка поиска короче этого в API не уходит (контракт: 2..100 символов). */
export const MIN_QUERY = 2;
export const MAX_QUERY = 100;
/** Код своего каталога среди источников поиска (так его называет API). */
export const CATALOG = 'catalog';

/** Как добавить результат в дневник: из источника (по внешнему идентификатору) или из каталога (по `title_id`). */
export type AddTarget = { kind: 'source'; source: string; externalId: string; media?: Media } | { kind: 'title'; id: number };

/** Результат поиска в одном виде для обоих источников данных: экран про оба варианта не знает. */
export interface Hit {
  key: string;
  name: string;
  /** Название на языке оригинала, если отличается от показанного. */
  original?: string;
  kind: string | null;
  year: number | null;
  /** Серий, у манги — глав. */
  episodes: number | null;
  media: Media;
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
}

export function fromSourceHit(hit: SourceHit): Hit {
  const original = hit.names.find((n) => n.kind === 'orig')?.name;
  const media = mediaOf(hit);
  const known = hit.source === CATALOG && hit.title_id != null ? hit.title_id : null;
  return {
    key: `${hit.source}:${hit.external_id}`,
    name: hit.display_name,
    original: original && original !== hit.display_name ? original : undefined,
    kind: hit.kind ?? null,
    year: hit.year ?? null,
    episodes: (hit.manga ? hit.manga.chapters_total : hit.episodes_total) ?? null,
    media,
    image: hit.image_url ?? null,
    inDiary: hit.in_diary ?? null,
    canAdd: hit.can_add,
    reason: hit.can_add_reason ?? null,
    target: known != null ? { kind: 'title', id: known } : { kind: 'source', source: hit.source, externalId: hit.external_id, ...(media === 'manga' ? { media } : {}) },
    titleId: hit.title_id ?? null,
    source: known != null ? null : { code: hit.source, externalId: hit.external_id },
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
    franchiseId: g.franchise_id ?? null,
    lead: hits.find((h) => h.key === `${g.source}:${g.external_id}`) ?? null,
  }));
}

export const isFranchise = (g: Group) => g.titles > 1 || g.lookup;

/** Число для палитры обложки из строки: у одного результата цвет всегда один. */
export function seedOf(key: string): number {
  let h = 0;
  for (const ch of key) h = (h * 31 + ch.codePointAt(0)!) | 0;
  return Math.abs(h);
}
