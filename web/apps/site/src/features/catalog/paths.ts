import type { components } from '@anime-hub/api/site';
import type { Media } from '../media';

export type ShelfKind = components['schemas']['ShelfKind'];

/** Адрес раздела каталога. */
export const catalogPath = (media: Media) => `/${media}`;

/** Адрес полки: `/anime/season/winter-2027`. */
export const shelfPath = (media: Media, kind: ShelfKind, slug: string) => `/${media}/${kind}/${slug}`;
