import { useCallback, useEffect, useState } from 'react';
import { haptic } from '../telegram';

const KEY = 'gesture-hints';
/** Сколько раз напоминаем о жесте, если им так и не воспользовались. */
const TIMES = 2;

type Seen = Partial<Record<string, number>>;

function read(): Seen {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '{}') as Seen;
  } catch {
    return {};
  }
}

function write(name: string, times: number): void {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...read(), [name]: times }));
  } catch {
    // без хранилища подсказка просто повторится
  }
}

/** Жест возможен только пальцем: с мышью подсказка сбивала бы с толку. */
const hasTouch = () => typeof window.matchMedia === 'function' && window.matchMedia('(pointer: coarse)').matches;

/**
 * Показывать ли подсказку о жесте, пока открыто то, к чему она относится (`active`). Всего пару раз; как только человек сделал жест (`learned`) — больше
 * никогда.
 */
export function useGestureHint(name: string, active: boolean): { shown: boolean; learned: () => void } {
  const [was, setWas] = useState(false);
  const [shown, setShown] = useState(false);
  if (was !== active) {
    setWas(active);
    setShown(active && hasTouch() && (read()[name] ?? 0) < TIMES);
  }
  useEffect(() => { if (shown) write(name, (read()[name] ?? 0) + 1); }, [shown, name]);
  const learned = useCallback(() => { haptic('tap'); write(name, TIMES); }, [name]);
  return { shown, learned };
}
