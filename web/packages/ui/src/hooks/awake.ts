import { useEffect } from 'react';

/** Сколько ждать после возврата в окно, прежде чем снова запускать декор, мс. */
export const WAKE_MS = 500;

/**
 * Следит, спит ли страница: окно без фокуса или скрыто. Пока окно скрыто, браузер выбрасывает нарисованное. Вернулись — он рисует слои заново, а
 * бесконечные анимации требуют кадр немедленно, и страница мелькает недорисованной: сначала фон, потом по одному блоки.
 *
 * Засыпать надо по потере фокуса, а не по скрытию: у скрытой страницы кадров уже нет, и остановка дошла бы до экрана только при возврате, то есть
 * поздно. Просыпается декор с задержкой, когда страница успела дорисоваться.
 */
export function onAwake(change: (awake: boolean) => void): () => void {
  let timer = 0;
  let focused = true;
  let awake = !document.hidden;
  const update = () => {
    window.clearTimeout(timer);
    if (focused && !document.hidden) {
      if (!awake) timer = window.setTimeout(() => { awake = true; change(true); }, WAKE_MS);
    } else if (awake) {
      awake = false;
      change(false);
    }
  };
  const blur = () => { focused = false; update(); };
  const focus = () => { focused = true; update(); };
  window.addEventListener('blur', blur);
  window.addEventListener('focus', focus);
  document.addEventListener('visibilitychange', update);
  return () => {
    window.clearTimeout(timer);
    window.removeEventListener('blur', blur);
    window.removeEventListener('focus', focus);
    document.removeEventListener('visibilitychange', update);
  };
}

/** Ставит `data-asleep` у `<html>`, пока страница спит: бесконечные CSS-анимации (`data-ambient`) в это время стоят (base.css). */
export function useSleepFlag(): void {
  useEffect(() => onAwake((awake) => { document.documentElement.toggleAttribute('data-asleep', !awake); }), []);
}
