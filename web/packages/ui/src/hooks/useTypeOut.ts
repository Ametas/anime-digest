import { useEffect, useState } from 'react';
import { reducedMotion } from './useReducedMotion';

export interface TypeOutOptions {
  /** `char`: по паре знаков (короткая подпись); `word`: целыми словами, чтобы строка не перескакивала посреди слова (длинный ответ). */
  by?: 'char' | 'word';
  /** Дольше этого печатать не будем, мс: длинный текст идёт быстрее. */
  limit?: number;
}

const TICK = { char: 18, word: 34 } as const;
/** Пауза после конца фразы и после абзаца, мс: речь с дыханием, а не бегущая строка. */
const SENTENCE = 110;
const PARAGRAPH = 220;

/** Где закончится следующий кусок: `step` знаков или столько же целых слов. */
function next(text: string, from: number, by: 'char' | 'word', step: number): number {
  if (by === 'char') return Math.min(text.length, from + step * 2);
  let at = from;
  for (let i = 0; i < step && at < text.length; i++) at += /^\s*\S+/.exec(text.slice(at))?.[0].length ?? text.length - at;
  return at;
}

/** Пауза перед следующим куском: только у речи словами. */
function pause(text: string, at: number, by: 'char' | 'word'): number {
  if (by === 'char') return 0;
  if (text.startsWith('\n\n', at)) return PARAGRAPH;
  return /[.!?…]»?$/.test(text.slice(Math.max(0, at - 2), at)) ? SENTENCE : 0;
}

/**
 * Текст «печатается»; новый текст начинает заново, `finish` показывает остаток сразу. В скрытой вкладке не печатаем: вернувшись, человек видит готовое.
 * При «уменьшить движение» — сразу целиком.
 */
export function useTypeOut(text: string, { by = 'char', limit = 9000 }: TypeOutOptions = {}): { shown: string; typing: boolean; finish: () => void } {
  const [state, setState] = useState({ text, len: reducedMotion() ? text.length : 0 });
  if (state.text !== text) setState({ text, len: reducedMotion() ? text.length : 0 });
  const len = state.text === text ? state.len : 0;
  const typing = len < text.length;
  // цикл живёт сам, а не от перерисовки к перерисовке: состояние только показывает, докуда он дошёл
  useEffect(() => {
    if (!typing) return;
    const show = (to: number) => setState((s) => (s.text === text ? { text, len: to } : s));
    const onHide = () => { if (document.hidden) show(text.length); };
    const units = by === 'char' ? text.length / 2 : text.split(/\s+/).length;
    const step = Math.max(1, Math.ceil((units * TICK[by]) / limit));
    let at = 0;
    let timer = 0;
    const tick = () => {
      at = next(text, at, by, step);
      show(at);
      if (at < text.length) timer = window.setTimeout(tick, TICK[by] + pause(text, at, by) / step);
    };
    timer = window.setTimeout(document.hidden ? onHide : tick, TICK[by]);
    document.addEventListener('visibilitychange', onHide);
    return () => { window.clearTimeout(timer); document.removeEventListener('visibilitychange', onHide); };
  }, [text, typing, by, limit]);
  return { shown: text.slice(0, len), typing, finish: () => setState({ text, len: text.length }) };
}
