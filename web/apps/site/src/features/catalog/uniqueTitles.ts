/** Страницы списка подряд без повторов: сервер готовит их по отдельности, и на стыке один тайтл может прийти дважды. */
export function uniqueTitles<T extends { title: { id: number } }>(items: readonly T[]): T[] {
  return [...new Map(items.map((x) => [x.title.id, x])).values()];
}
