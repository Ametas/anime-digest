import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useSleepFlag, WAKE_MS } from './awake';

const show = (hidden: boolean) => {
  vi.spyOn(document, 'hidden', 'get').mockReturnValue(hidden);
  document.dispatchEvent(new Event('visibilitychange'));
};
const asleep = () => document.documentElement.hasAttribute('data-asleep');

beforeEach(() => vi.useFakeTimers());
afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); document.documentElement.removeAttribute('data-asleep'); });

it('страница засыпает сразу, а просыпается, когда успела дорисоваться', () => {
  const { unmount } = renderHook(() => useSleepFlag());
  expect(asleep()).toBe(false);
  show(true);
  expect(asleep()).toBe(true);
  show(false);
  vi.advanceTimersByTime(WAKE_MS - 1);
  expect(asleep()).toBe(true);
  vi.advanceTimersByTime(1);
  expect(asleep()).toBe(false);
  // быстро переключились туда и обратно: старый таймер не будит спящую страницу
  show(true); show(false); show(true);
  vi.advanceTimersByTime(WAKE_MS * 2);
  expect(asleep()).toBe(true);
  unmount();
});

it('засыпает по потере фокуса, ещё до того как окно скроется', () => {
  const { unmount } = renderHook(() => useSleepFlag());
  window.dispatchEvent(new Event('blur'));
  expect(asleep()).toBe(true);
  // окно открыли, но фокус в другом: декор стоит
  show(true); show(false);
  vi.advanceTimersByTime(WAKE_MS * 2);
  expect(asleep()).toBe(true);
  window.dispatchEvent(new Event('focus'));
  vi.advanceTimersByTime(WAKE_MS);
  expect(asleep()).toBe(false);
  unmount();
});
