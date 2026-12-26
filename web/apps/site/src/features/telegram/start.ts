/** Экраны, которые можно открыть ссылкой `t.me/<бот>?startapp=<экран>_<метка>_<дополнение>`. Остальное открывает главную: ссылку пишет кто угодно. */
const SCREENS: Record<string, string> = {
  home: '/', diary: '/diary', schedule: '/schedule', recommendations: '/recommendations', search: '/search', friends: '/friends',
};

export interface Start {
  path?: string;
  /** Откуда пришли, для аналитики: `channel-news`, `bot-diary`. */
  tag?: string;
  /** Уведомление о серии, из которого открыли: на него больше не напоминаем. */
  delivery?: number;
  /** Код приглашения в друзья: на экране друзей сразу видно, кто зовёт. */
  invite?: string;
}

/** Разбирает параметр запуска: `anime-5_channel-news` — тайтл из поста, `anime-5_bot-diary_d17` — из уведомления, `friends_invite_inv-<код>` — приглашение. */
export function parseStart(param: string | null): Start {
  const [screen = '', tag, extra = ''] = (param ?? '').split('_', 3);
  const [, media, id] = /^(anime|manga)-(\d{1,18})$/.exec(screen) ?? [];
  const path = id ? `/${media}/${id}` : Object.hasOwn(SCREENS, screen) ? SCREENS[screen] : undefined;
  const delivery = /^d(\d{1,15})$/.exec(extra)?.[1];
  const invite = /^inv-([a-z2-7]{16})$/.exec(extra)?.[1];
  return {
    ...(path ? { path } : {}), ...(tag && /^[a-z0-9-]{1,40}$/.test(tag) ? { tag } : {}),
    ...(delivery ? { delivery: Number(delivery) } : {}), ...(invite ? { invite } : {}),
  };
}
