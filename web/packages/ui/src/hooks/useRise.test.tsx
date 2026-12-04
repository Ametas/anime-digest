import { renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { resetRise, useRise } from './useRise';

beforeEach(() => resetRise());

describe('useRise', () => {
  it('блоки получают очередь по порядку монтирования', () => {
    const a = renderHook(() => useRise()).result.current;
    const b = renderHook(() => useRise()).result.current;
    expect(a.style).toEqual({ '--i': 0 });
    expect(b.style).toEqual({ '--i': 1 });
    expect(a['data-rise']).toBe('');
  });

  it('очередь обрезана шестнадцатым местом, сброс начинает заново', () => {
    let last = 0;
    for (let i = 0; i < 20; i++) last = (renderHook(() => useRise()).result.current.style as Record<string, number>)['--i']!;
    expect(last).toBe(16);
    resetRise();
    expect(renderHook(() => useRise()).result.current.style).toEqual({ '--i': 0 });
  });
});
