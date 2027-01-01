/** Экраны админки по разделам. Порядок здесь — порядок в меню; подписи — `nav.sections.*` и `nav.pages.*`. */
export const SECTIONS = [
  { key: 'today', pages: [{ key: 'today', path: '/' }] },
  { key: 'channel', pages: [{ key: 'week', path: '/channel' }, { key: 'posts', path: '/channel/posts' }, { key: 'rubrics', path: '/channel/rubrics' }, { key: 'memory', path: '/channel/memory' }] },
  { key: 'people', pages: [{ key: 'users', path: '/users' }, { key: 'payments', path: '/payments' }, { key: 'visits', path: '/visits' }, { key: 'awards', path: '/awards' }] },
  { key: 'catalog', pages: [{ key: 'sources', path: '/catalog' }, { key: 'quarantine', path: '/catalog/quarantine' }, { key: 'franchises', path: '/catalog/franchises' }, { key: 'tags', path: '/tags' }, { key: 'opinions', path: '/opinions' }] },
  { key: 'models', pages: [{ key: 'roles', path: '/models' }, { key: 'connections', path: '/models/connections' }, { key: 'arena', path: '/arena' }, { key: 'frames', path: '/models/frames' }, { key: 'recs', path: '/recs' }] },
  { key: 'settings', pages: [{ key: 'features', path: '/features' }, { key: 'look', path: '/look' }, { key: 'access', path: '/access' }, { key: 'system', path: '/system' }] },
] as const;

export type Section = (typeof SECTIONS)[number];
export type Page = Section['pages'][number];
export type PageKey = Page['key'];

const ALL = SECTIONS.flatMap((section) => section.pages.map((page) => ({ section, page })));

/** Раздел и экран по адресу; незнакомый адрес — «Сегодня». */
export const placeOf = (pathname: string) => ALL.find(({ page }) => page.path === (pathname.replace(/\/+$/, '') || '/')) ?? ALL[0]!;

/** Сколько дел ждёт на экране: число рядом с пунктом меню. */
export type Counts = Partial<Record<PageKey, number>>;
export const totalOf = (section: Section, counts: Counts) => section.pages.reduce((sum, page) => sum + (counts[page.key] ?? 0), 0);
