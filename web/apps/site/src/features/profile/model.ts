import type { Profile, ProfileBlock } from './hooks';

type Event = Profile['activity'][number];

/** Ключ перевода и параметры подписи события ленты. Поля `data` приходят необязательными: подпись не ломается, если поля нет. */
export function eventLabel(e: Event): { key: string; values: Record<string, string | number> } {
  const data = (e.data ?? {}) as Record<string, unknown>;
  const num = (v: unknown) => (typeof v === 'number' ? v : undefined);
  switch (e.kind) {
    case 'added':
      return { key: 'profile.activity.added', values: {} };
    case 'status':
      return typeof data.to === 'string' || typeof data.status === 'string'
        ? { key: 'profile.activity.status', values: { status: String(data.to ?? data.status) } }
        : { key: 'profile.activity.statusPlain', values: {} };
    case 'progress': {
      const n = num(data.to) ?? num(data.progress);
      return n === undefined ? { key: 'profile.activity.progressPlain', values: {} } : { key: 'profile.activity.progress', values: { count: n } };
    }
    case 'rating': {
      const n = num(data.to);
      return n === undefined ? { key: 'profile.activity.ratingPlain', values: {} } : { key: 'profile.activity.rating', values: { rating: n } };
    }
    default:
      return { key: 'profile.activity.other', values: {} };
  }
}

/** Первая буква имени для аватара-заглушки. */
export function initialOf(name: string): string {
  return Array.from(name.trim())[0]?.toUpperCase() ?? '?';
}

/** Доля просмотренного, 0…100; без числа серий — 0. */
export function shareOf(progress: number, total: number | null): number {
  return total ? Math.max(0, Math.min(100, Math.round((progress / total) * 100))) : 0;
}

/** «Сегодня», «вчера», «3 дня назад» и дальше короткая дата: `Intl`, без своих склонений. */
export function whenLabel(iso: string, now: Date, locale: string): string {
  const at = new Date(iso);
  const day = (d: Date) => Math.floor(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 86_400_000);
  const days = day(now) - day(at);
  if (days >= 0 && days < 7) return new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(-days, 'day');
  return new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short' }).format(at);
}

/** Образец для друга с доступом к истории, который ещё не открыл секреты.
 * Для реального друга ничего не вычисляем в браузере — права проверяет API. */
export function previewProfile(p: Profile, hidden: ReadonlySet<ProfileBlock>): Profile {
  return {
    ...p,
    pro: false,
    stats: hidden.has('stats') ? null : p.stats,
    genres: hidden.has('genres') ? [] : p.genres,
    watching: hidden.has('watching') ? [] : p.watching,
    favorites: hidden.has('favorites') ? [] : p.favorites,
    activity: hidden.has('activity') ? [] : p.activity,
    achievements: hidden.has('achievements') || !p.achievements ? null : {
      ...p.achievements,
      items: p.achievements.items.map((item) => item.secret ? { ...item, condition: null } : item),
    },
  };
}
