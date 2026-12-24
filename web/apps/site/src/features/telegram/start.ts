/** Экраны, которые можно открыть ссылкой `t.me/<бот>?startapp=<экран>_<метка>`. Остальное открывает главную: ссылку пишет кто угодно. */
const SCREENS: Record<string, string> = { home: '/', diary: '/diary', schedule: '/schedule', recommendations: '/recommendations', search: '/search' };

export interface Start {
  path?: string;
  /** Откуда пришли, для аналитики: `channel-news`, `bot-diary`. */
  tag?: string;
}

/** Разбирает параметр запуска: `anime-5_channel-news` — тайтл 5 по ссылке из поста с новостью. */
export function parseStart(param: string | null): Start {
  const [screen = '', tag] = (param ?? '').split('_', 2);
  const title = /^anime-(\d{1,18})$/.exec(screen)?.[1];
  const path = title ? `/anime/${title}` : Object.hasOwn(SCREENS, screen) ? SCREENS[screen] : undefined;
  return { ...(path ? { path } : {}), ...(tag && /^[a-z0-9-]{1,40}$/.test(tag) ? { tag } : {}) };
}
