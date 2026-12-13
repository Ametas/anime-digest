import { render } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { SeasonFx } from './SeasonFx';

vi.mock('./fx', () => ({ build: () => [], draw: vi.fn(), step: vi.fn() }));

afterEach(() => vi.restoreAllMocks());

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
