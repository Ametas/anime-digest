import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { onAwake, WAKE_MS } from './awake';

const show = (hidden: boolean) => {
  vi.spyOn(document, 'hidden', 'get').mockReturnValue(hidden);
  document.dispatchEvent(new Event('visibilitychange'));
};
let awake = true;
const asleep = () => !awake;
const watch = () => onAwake((now) => { awake = now; });

beforeEach(() => { vi.useFakeTimers(); awake = true; });
afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); });

it('страница засыпает сразу, а просыпается, когда успела дорисоваться', () => {
  const stop = watch();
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
  stop();
});

it('засыпает по потере фокуса, ещё до того как окно скроется', () => {
  const stop = watch();
  window.dispatchEvent(new Event('blur'));
  expect(asleep()).toBe(true);
  // окно открыли, но фокус в другом: декор стоит
  show(true); show(false);
  vi.advanceTimersByTime(WAKE_MS * 2);
  expect(asleep()).toBe(true);
  window.dispatchEvent(new Event('focus'));
  vi.advanceTimersByTime(WAKE_MS);
  expect(asleep()).toBe(false);
  stop();
});
