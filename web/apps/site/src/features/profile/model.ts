import type { Profile, ProfileBlock } from './hooks';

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
