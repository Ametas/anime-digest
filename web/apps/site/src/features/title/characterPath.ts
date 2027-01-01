/** Адрес страницы персонажа: `/character/{id}-{slug}`; слово даёт API, без него — только id. */
export function characterPath(id: number, slug: string): string {
  return slug ? `/character/${id}-${slug}` : `/character/${id}`;
}
