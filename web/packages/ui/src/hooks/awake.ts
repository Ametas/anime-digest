import { useEffect } from 'react';

/** Сколько ждать после возврата на вкладку, прежде чем снова запускать декор, мс. */
export const WAKE_MS = 500;

/**
 * Следит, спит ли страница. Пока вкладка или окно скрыты, браузер выбрасывает нарисованное. Вернулись — он рисует слои заново, а бесконечные анимации
 * требуют кадр немедленно, и страница мелькает недорисованной: сначала фон, потом по одному блоки. Поэтому декор просыпается не сразу.
 */
export function onAwake(change: (awake: boolean) => void): () => void {
  let timer = 0;
  const listen = () => {
    window.clearTimeout(timer);
    if (document.hidden) change(false);
    else timer = window.setTimeout(() => change(true), WAKE_MS);
  };
  document.addEventListener('visibilitychange', listen);
  return () => { window.clearTimeout(timer); document.removeEventListener('visibilitychange', listen); };
}

/** Ставит `data-asleep` у `<html>`, пока страница спит: бесконечные CSS-анимации (`data-ambient`) в это время стоят (base.css). */
export function useSleepFlag(): void {
  useEffect(() => onAwake((awake) => { document.documentElement.toggleAttribute('data-asleep', !awake); }), []);
}
