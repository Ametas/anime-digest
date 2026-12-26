import { type RefObject, useLayoutEffect } from 'react';
import { reducedMotion } from './useReducedMotion';

const DURATION = 520;

/**
 * Обёртка растёт по высоте вместе с содержимым: при появлении — от нуля, потом — когда содержимое прибавилось (подгрузился ещё один пункт). На время роста
 * ставит `data-growing`: по нему обёртка прячет выступающее (подсказки сбоку от неё в покое видны, поэтому не `AutoHeight`). `when` — нужно ли расти сейчас.
 */
export function useGrow(outer: RefObject<HTMLElement | null>, inner: RefObject<HTMLElement | null>, when: () => boolean = () => true): void {
  useLayoutEffect(() => {
    const box = outer.current;
    const content = inner.current;
    if (!box?.animate || !content || typeof ResizeObserver === 'undefined') return;
    let known = 0;
    let growth: Animation | null = null;
    const grow = () => {
      const next = content.offsetHeight;
      if (next === known) return;
      // прошлый рост мог не закончиться: продолжаем с видимой высоты
      const from = growth?.playState === 'running' ? box.offsetHeight : known;
      known = next;
      growth?.cancel();
      if (reducedMotion() || !when()) return;
      box.setAttribute('data-growing', '');
      const current = box.animate({ height: [`${from}px`, `${next}px`] }, { duration: DURATION, easing: 'cubic-bezier(.2,.8,.2,1)' });
      growth = current;
      current.onfinish = () => { if (growth === current) box.removeAttribute('data-growing'); };
    };
    // первый раз — до отрисовки, иначе мелькнула бы полная высота
    grow();
    const observer = new ResizeObserver(grow);
    observer.observe(content);
    return () => { observer.disconnect(); growth?.cancel(); box.removeAttribute('data-growing'); };
    // `when` читается при каждом росте, подписка от него не зависит
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [outer, inner]);
}
