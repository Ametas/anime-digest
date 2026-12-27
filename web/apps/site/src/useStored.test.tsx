import { act, renderHook } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { useStored } from './useStored';

const values = ['a', 'b'] as const;
afterEach(() => { vi.restoreAllMocks(); localStorage.clear(); });

it('помнит выбор, а незнакомое значение заменяет первым', () => {
  localStorage.setItem('k', 'устарело');
  const { result, unmount } = renderHook(() => useStored('k', values));
  expect(result.current[0]).toBe('a');
  act(() => result.current[1]('b'));
  unmount();
  expect(renderHook(() => useStored('k', values)).result.current[0]).toBe('b');
});

it('без хранилища работает до перезагрузки', () => {
  vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('нет'); });
  vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('нет'); });
  const { result } = renderHook(() => useStored('k', values));
  act(() => result.current[1]('b'));
  expect(result.current[0]).toBe('b');
});
