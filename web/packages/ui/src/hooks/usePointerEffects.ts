import { useEffect } from 'react';

/** Точка входа курсора в элемент в его координатах: от неё растёт радиальная заливка кнопок в ряду. */
export function setEntryPoint(el: HTMLElement, clientX: number, clientY: number): void {
  const r = el.getBoundingClientRect();
  el.style.setProperty('--x', `${clientX - r.left}px`);
  el.style.setProperty('--y', `${clientY - r.top}px`);
}

const closest = (target: EventTarget | null, selector: string) => (target instanceof Element ? (target.closest(selector) as HTMLElement | null) : null);

/**
 * Глобальная «мелочь» движения из демо, на один слушатель документа вместо слушателя на каждом элементе:
 * `[data-rad]` — радиальная заливка идёт от точки, куда курсор вошёл или откуда вышел. Сам вид задают стили компонентов через `--x`, `--y`.
 */
export function usePointerEffects(): void {
  useEffect(() => {
    const onEdge = (e: PointerEvent) => {
      const el = closest(e.target, '[data-rad]');
      if (el) setEntryPoint(el, e.clientX, e.clientY);
    };
    document.addEventListener('pointerover', onEdge);
    document.addEventListener('pointerout', onEdge);
    return () => {
      document.removeEventListener('pointerover', onEdge);
      document.removeEventListener('pointerout', onEdge);
    };
  }, []);
}
