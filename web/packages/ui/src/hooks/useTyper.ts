import { useEffect, useState } from 'react';
import { reducedMotion } from './useReducedMotion';

/**
 * «Печатающаяся» подсказка: слово набирается по букве (60–110 мс), держится 1.6 с, стирается (26 мс на букву), пауза 0.38 с, дальше следующее.
 * Пока `active` ложно (поле в фокусе или в нём уже есть текст) — пустая строка и таймеры не работают. С «уменьшить движение» — первое слово целиком.
 */
export function useTyper(words: readonly string[], active: boolean): string {
  const [text, setText] = useState('');
  const still = reducedMotion();
  useEffect(() => {
    if (!active || words.length === 0 || still) return;
    let timer = 0;
    let word = 0;
    let len = 0;
    let dir = 1;
    const tick = () => {
      const w = words[word % words.length]!;
      len += dir;
      setText(w.slice(0, len));
      if (dir > 0) {
        if (len >= w.length) { dir = -1; timer = window.setTimeout(tick, 1600); return; }
        timer = window.setTimeout(tick, 60 + Math.random() * 50);
      } else {
        if (len <= 0) { dir = 1; word++; timer = window.setTimeout(tick, 380); return; }
        timer = window.setTimeout(tick, 26);
      }
    };
    timer = window.setTimeout(tick, 380);
    return () => window.clearTimeout(timer);
  }, [words, active, still]);
  if (!active) return '';
  return still ? (words[0] ?? '') : text;
}
