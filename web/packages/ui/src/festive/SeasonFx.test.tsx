import { render } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { WAKE_MS } from '../hooks/awake';
import { SeasonFx } from './SeasonFx';

vi.mock('./fx', () => ({ build: () => [], draw: vi.fn(), step: vi.fn() }));

afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); });

it.each([60, 120, 144])('при %i Гц рисует фон около 60 раз за секунду', (hz) => {
  const clearRect = vi.fn();
  const context = { clearRect, setTransform: vi.fn() };
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(context as unknown as CanvasRenderingContext2D);
  let frame!: FrameRequestCallback;
  vi.spyOn(window, 'requestAnimationFrame').mockImplementation((callback) => { frame = callback; return 1; });
  vi.spyOn(performance, 'now').mockReturnValue(0);
  render(<SeasonFx season="winter" light={false} on />);
  for (let i = 0; i < hz; i++) frame(i * 1000 / hz);
  expect(clearRect).toHaveBeenCalledTimes(60);
});

it('после возврата на вкладку снег ждёт, пока страница дорисуется', () => {
  vi.useFakeTimers();
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ clearRect: vi.fn(), setTransform: vi.fn() } as unknown as CanvasRenderingContext2D);
  const frame = vi.spyOn(window, 'requestAnimationFrame').mockReturnValue(1);
  const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(false);
  render(<SeasonFx season="winter" light={false} on />);
  frame.mockClear();
  for (const now of [true, false]) { hidden.mockReturnValue(now); document.dispatchEvent(new Event('visibilitychange')); }
  vi.advanceTimersByTime(WAKE_MS - 1);
  expect(frame).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1);
  expect(frame).toHaveBeenCalled();
});
