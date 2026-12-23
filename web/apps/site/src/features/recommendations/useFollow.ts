import { reducedMotion } from '@anime-hub/ui';
import { type RefObject, useEffect } from 'react';

/** Сколько оставить над началом ответа, когда он дорос до верха экрана. */
const TOP = 96;
const GAP = 20;

/**
 * Лента едет за растущим ответом, но только пока видно его начало: длинный ответ печатается быстрее, чем читают, и иначе его пришлось бы отматывать назад.
 * Прокрутили вверх сами — больше не мешаем до следующего вопроса (`turn`).
 */
export function useFollow(feed: RefObject<HTMLElement | null>, composer: RefObject<HTMLElement | null>, turn: number): void {
  useEffect(() => {
    const el = feed.current;
    if (!el || turn === 0) return;
    let follow = true;
    const move = (behavior: ScrollBehavior) => {
      const last = el.lastElementChild?.getBoundingClientRect();
      const floor = composer.current?.getBoundingClientRect().top;
      if (!follow || !last || floor === undefined) return;
      const by = Math.min(last.bottom + GAP - floor, last.top - TOP);
      if (by > 1) window.scrollBy({ top: by, behavior });
    };
    const release = (e: Event) => { if (!(e instanceof WheelEvent) || e.deltaY < 0) follow = false; };
    move(reducedMotion() ? 'instant' : 'smooth');
    const watch = new ResizeObserver(() => move('instant'));
    watch.observe(el);
    window.addEventListener('wheel', release, { passive: true });
    window.addEventListener('touchmove', release, { passive: true });
    return () => { watch.disconnect(); window.removeEventListener('wheel', release); window.removeEventListener('touchmove', release); };
  }, [feed, composer, turn]);
}
