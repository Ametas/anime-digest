import { reducedMotion } from '@anime-hub/ui';
import { useEffect, useState } from 'react';

/** Текст «печатается» по два знака каждые 18 мс; новый текст начинает заново. При «уменьшить движение» — сразу целиком. */
export function useTypeOut(text: string): { shown: string; typing: boolean } {
  const [state, setState] = useState({ text, len: reducedMotion() ? text.length : 0 });
  if (state.text !== text) setState({ text, len: reducedMotion() ? text.length : 0 });
  const len = state.text === text ? state.len : 0;
  useEffect(() => {
    if (len >= text.length) return;
    const timer = window.setTimeout(() => setState((s) => (s.text === text ? { text, len: Math.min(text.length, s.len + 2) } : s)), 18);
    return () => window.clearTimeout(timer);
  }, [text, len]);
  return { shown: text.slice(0, len), typing: len < text.length };
}
