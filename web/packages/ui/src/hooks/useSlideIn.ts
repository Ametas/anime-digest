import { type RefObject, useLayoutEffect, useRef } from 'react';
import { reducedMotion } from './useReducedMotion';

/** Откуда выезжает, px. */
const SHIFT = 48;

/**
 * Содержимое сменилось: новое въезжает с той стороны, где оно лежит, — следующее справа, прошлое слева. Чем его сменили (свайпом, нажатием, стрелкой),
 * неважно. Порядок — по `values`; чего там нет, сравнивается как строка (дни — даты ISO, поэтому прошлая неделя окажется слева). Элемент кладём в `data-slide-track`,
 * иначе сдвиг на мгновение растянет экран.
 */
export function useSlideIn(ref: RefObject<HTMLElement | null>, value: string, values: readonly string[] = []): void {
  const shown = useRef(value);
  useLayoutEffect(() => {
    const from = shown.current;
    shown.current = value;
    const el = ref.current;
    if (from === value || !el || reducedMotion() || typeof el.animate !== 'function') return;
    const [a, b] = [values.indexOf(from), values.indexOf(value)];
    const forward = a >= 0 && b >= 0 ? a < b : from < value;
    el.animate([{ transform: `translateX(${forward ? SHIFT : -SHIFT}px)`, opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 300, easing: 'ease-out' });
  });
}
