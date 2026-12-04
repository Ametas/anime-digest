import { act, renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTyper } from './useTyper';

afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

function motion(reduced: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: reduced, media: query, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false }));
}

describe('useTyper', () => {
  it('с «уменьшить движение» сразу первое слово целиком', () => {
    motion(true);
    const { result } = renderHook(() => useTyper(['Фрирен', 'Бибоп'], true));
    expect(result.current).toBe('Фрирен');
  });

  it('иначе набирает слово по букве, а неактивный — молчит', async () => {
    motion(false);
    vi.useFakeTimers();
    const words = ['Фри'];
    const { result, rerender } = renderHook(({ on }) => useTyper(words, on), { initialProps: { on: true } });
    expect(result.current).toBe('');
    await act(async () => { await vi.advanceTimersByTimeAsync(380 + 500); });
    expect(result.current).toBe('Фри');
    rerender({ on: false });
    expect(result.current).toBe('');
  });
});
