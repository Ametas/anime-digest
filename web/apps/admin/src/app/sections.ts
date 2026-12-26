/** Разделы админки: порядок как в демо. Ключ — часть пути, пустой — обзор. */
export const SECTIONS = ['overview', 'visits', 'payments', 'users', 'catalog', 'system', 'models', 'arena', 'tags', 'recs', 'awards', 'editorial', 'look', 'access'] as const;
export type Section = (typeof SECTIONS)[number];

export const pathOf = (s: Section) => (s === 'overview' ? '/' : `/${s}`);

export function sectionOf(pathname: string): Section {
  const first = pathname.split('/')[1] ?? '';
  return SECTIONS.find((s) => s === first) ?? 'overview';
}
