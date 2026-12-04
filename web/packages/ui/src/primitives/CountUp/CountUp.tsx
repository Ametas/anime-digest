import { useEffect, useState } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';

export interface CountUpProps {
  value: number;
  /** Как показать число (разделители, запятая): форматирование — забота вызывающего (`Intl`). */
  format?: (n: number) => string;
  /** Сколько длится набор, мс. */
  duration?: number;
}

/** Число, которое при появлении «набегает» от нуля до значения (кубическое замедление, 0.9 с). С «уменьшить движение» сразу показывает итог. */
export function CountUp({ value, format = String, duration = 900 }: CountUpProps) {
  const instant = reducedMotion();
  const [shown, setShown] = useState(0);
  useEffect(() => {
    if (instant) return;
    const start = performance.now();
    let raf = 0;
    const frame = (now: number) => {
      const p = Math.min(1, (now - start) / duration);
      setShown(value * (1 - Math.pow(1 - p, 3)));
      if (p < 1) raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [value, duration, instant]);
  return <>{format(Math.round(instant ? value : shown))}</>;
}
