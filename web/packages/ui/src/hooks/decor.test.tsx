import { render, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { WAKE_MS } from './awake';
import { DECOR_FPS, onDecorFrame, useAmbient, useDecorHold } from './decor';

beforeEach(() => { vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame', 'performance'] }); });
afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); });

it('все подписчики рисуют в одном кадре, около 30 раз в секунду', () => {
  const a = vi.fn();
  const b = vi.fn();
  const stops = [onDecorFrame(a), onDecorFrame(b)];
  vi.advanceTimersByTime(2000);
  expect(a.mock.calls.length).toBeGreaterThan(DECOR_FPS * 2 * 0.85);
  expect(a.mock.calls.length).toBeLessThanOrEqual(DECOR_FPS * 2 + 1);
  expect(b.mock.calls.map((c) => c[0])).toEqual(a.mock.calls.map((c) => c[0]));
  stops.forEach((stop) => stop());
  a.mockClear();
  vi.advanceTimersByTime(500);
  expect(a).not.toHaveBeenCalled();
});

it('под открытой шторкой и без фокуса декор стоит, а потом продолжает без прыжка', () => {
  const draw = vi.fn();
  const stop = onDecorFrame(draw);
  vi.advanceTimersByTime(200);
  const hold = renderHook(({ open }) => useDecorHold(open), { initialProps: { open: true } });
  draw.mockClear();
  vi.advanceTimersByTime(5000);
  expect(draw).not.toHaveBeenCalled();
  hold.rerender({ open: false });
  vi.advanceTimersByTime(100);
  expect(draw).toHaveBeenCalled();
  expect(Math.max(...draw.mock.calls.map((c) => c[1] as number))).toBeLessThanOrEqual(100);
  window.dispatchEvent(new Event('blur'));
  draw.mockClear();
  vi.advanceTimersByTime(1000);
  expect(draw).not.toHaveBeenCalled();
  window.dispatchEvent(new Event('focus'));
  vi.advanceTimersByTime(WAKE_MS + 100);
  expect(draw).toHaveBeenCalled();
  stop();
});

it('двигает время бесконечных CSS-анимаций, а переходы не трогает', () => {
  const { container } = render(<i data-ambient="" />);
  const css = { animationName: 'sway', currentTime: 0 };
  const transition = { transitionProperty: 'transform', currentTime: 0 };
  (container.firstElementChild as HTMLElement).getAnimations = () => [css, transition] as unknown as Animation[];
  const { unmount } = renderHook(() => useAmbient());
  vi.advanceTimersByTime(1000);
  expect(css.currentTime).toBeGreaterThan(700);
  expect(css.currentTime).toBeLessThanOrEqual(1000);
  expect(transition.currentTime).toBe(0);
  unmount();
});
