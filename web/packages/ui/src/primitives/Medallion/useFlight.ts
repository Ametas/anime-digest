import { type RefObject, useLayoutEffect, useRef } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';

export type DiskRef = RefObject<HTMLSpanElement | null>;

/** Измеряем диски только при переходе. На обратном пути учитываем поворот экрана и ранний Esc. */
export function useFlight(origin?: DiskRef, returning = false) {
  const target = useRef<HTMLSpanElement>(null);
  const flight = useRef<Animation | null>(null);

  useLayoutEffect(() => {
    const source = origin?.current;
    if (!source || !target.current?.animate || reducedMotion()) return;
    const hide = source.animate({ opacity: [0, 0] }, { fill: 'both', duration: 1 });
    return () => {
      hide.cancel();
      flight.current?.cancel();
    };
  }, [origin]);

  useLayoutEffect(() => {
    const disk = target.current;
    const source = origin?.current;
    if (!disk?.animate || !source || reducedMotion()) return;
    const current = getComputedStyle(disk).transform;
    flight.current?.cancel();
    const from = source.getBoundingClientRect();
    const to = disk.getBoundingClientRect();
    if (!from.width || !to.width) return;
    const x = from.left - to.left + (from.width - to.width) / 2;
    const y = from.top - to.top + (from.height - to.height) / 2;
    const small = `translate(${x}px, ${y}px) scale(${from.width / to.width})`;
    flight.current = disk.animate({
      transform: returning ? [current, small] : [small, 'none'],
    }, returning
      ? { duration: 260, easing: 'cubic-bezier(.45,0,.4,1)', fill: 'forwards' }
      : { duration: 430, easing: 'cubic-bezier(.2,.8,.2,1)' });
  }, [origin, returning]);

  return target;
}
