import { useEffect } from 'react';

/** Точка входа курсора в элемент в его координатах: от неё растёт радиальная заливка кнопок в ряду. */
export function setEntryPoint(el: HTMLElement, clientX: number, clientY: number): void {
  const r = el.getBoundingClientRect();
  el.style.setProperty('--x', `${clientX - r.left}px`);
  el.style.setProperty('--y', `${clientY - r.top}px`);
}

/** Наклон в градусах по положению курсора внутри элемента: ±6° по каждой оси, центр — ноль. */
export function tiltOf(rect: { left: number; top: number; width: number; height: number }, clientX: number, clientY: number): { ry: number; rx: number } {
  return { ry: ((clientX - rect.left) / rect.width - 0.5) * 12, rx: (0.5 - (clientY - rect.top) / rect.height) * 12 };
}

const closest = (target: EventTarget | null, selector: string) => (target instanceof Element ? (target.closest(selector) as HTMLElement | null) : null);

/**
 * Две глобальные «мелочи» движения из демо, на один слушатель документа вместо слушателя на каждом элементе:
 * `[data-rad]` — радиальная заливка идёт от точки, куда курсор вошёл или откуда вышел; `[data-tilt]` — лёгкий наклон обложки за курсором (мышь,
 * без «уменьшить движение»). Сам вид задают стили компонентов через `--x`, `--y`, `--rx`, `--ry`.
 */
export function usePointerEffects(): void {
  useEffect(() => {
    const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
    let tilted: HTMLElement | null = null;
    const untilt = () => {
      tilted?.style.removeProperty('--rx');
      tilted?.style.removeProperty('--ry');
      tilted = null;
    };
    const onEdge = (e: PointerEvent) => {
      const el = closest(e.target, '[data-rad]');
      if (el) setEntryPoint(el, e.clientX, e.clientY);
    };
    const onMove = (e: PointerEvent) => {
      if (reduced || e.pointerType !== 'mouse') return;
      const el = closest(e.target, '[data-tilt]');
      if (tilted && tilted !== el) untilt();
      if (!el) return;
      const { rx, ry } = tiltOf(el.getBoundingClientRect(), e.clientX, e.clientY);
      el.style.setProperty('--ry', `${ry.toFixed(2)}deg`);
      el.style.setProperty('--rx', `${rx.toFixed(2)}deg`);
      tilted = el;
    };
    document.addEventListener('pointerover', onEdge);
    document.addEventListener('pointerout', onEdge);
    document.addEventListener('pointermove', onMove);
    document.addEventListener('pointerleave', untilt);
    return () => {
      document.removeEventListener('pointerover', onEdge);
      document.removeEventListener('pointerout', onEdge);
      document.removeEventListener('pointermove', onMove);
      document.removeEventListener('pointerleave', untilt);
      untilt();
    };
  }, []);
}
