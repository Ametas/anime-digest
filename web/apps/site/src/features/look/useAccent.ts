import { useSyncExternalStore } from 'react';

/** Текущий цвет акцента темы (`--accent` у `<html>`). Тема и сезон меняются атрибутами `<html>` — подписываемся на них, а не на рендер. */
export function useAccent(): string {
  return useSyncExternalStore(
    (cb) => {
      const observer = new MutationObserver(cb);
      observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-look', 'data-season', 'data-fest', 'class', 'style'] });
      return () => observer.disconnect();
    },
    () => getComputedStyle(document.documentElement).getPropertyValue('--accent').trim(),
    () => '',
  );
}
