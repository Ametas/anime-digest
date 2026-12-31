import { useSyncExternalStore } from 'react';

/** Подходит ли экран под медиазапрос; следит за изменением. Для случаев, когда на узком экране другая разметка, а не только другие стили. */
export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (changed) => {
      const list = window.matchMedia(query);
      list.addEventListener('change', changed);
      return () => list.removeEventListener('change', changed);
    },
    () => window.matchMedia(query).matches,
    () => false,
  );
}
