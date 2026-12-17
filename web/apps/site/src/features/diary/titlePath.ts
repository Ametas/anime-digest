/** Адрес страницы тайтла: `/anime/{id}-{slug}`; без слова (японское название и т. п.) — `/anime/{id}`. Слово даёт API (`slug`). */
export function titlePath(id: number, slug?: string | null): string {
  return slug ? `/anime/${id}-${slug}` : `/anime/${id}`;
}

/** id из части адреса (`9253-steins-gate` → 9253); не число — `null`. */
export function titleIdOf(ref: string | undefined): number | null {
  const m = /^(\d+)(?:-|$)/.exec(ref ?? '');
  const id = m ? Number(m[1]) : NaN;
  return Number.isSafeInteger(id) && id > 0 ? id : null;
}
