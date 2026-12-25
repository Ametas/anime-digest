import type { Media } from '../media';

/** Адрес страницы тайтла: `/anime/{id}-{slug}` или `/manga/{id}-{slug}`; без слова (японское название и т. п.) — только id. Слово даёт API (`slug`). */
export function titlePath(id: number, slug?: string | null, media: Media = 'anime'): string {
  return slug ? `/${media}/${id}-${slug}` : `/${media}/${id}`;
}

/** id из части адреса (`9253-steins-gate` → 9253); не число — `null`. */
export function titleIdOf(ref: string | undefined): number | null {
  const m = /^(\d+)(?:-|$)/.exec(ref ?? '');
  const id = m ? Number(m[1]) : NaN;
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}
