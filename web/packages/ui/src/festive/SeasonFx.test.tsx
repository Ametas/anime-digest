import { render } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import * as fx from './fx';
import { SeasonFx } from './SeasonFx';

afterEach(() => { vi.useRealTimers(); vi.restoreAllMocks(); });

it('первый кадр рисует сразу, снежинки под блоком — мягкие', () => {
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ clearRect: vi.fn(), setTransform: vi.fn() } as unknown as CanvasRenderingContext2D);
  const flake = { ...fx.spawn('winter', false, 100, 100, true), amp: 0, vx: 0, vy: 0 };
  vi.spyOn(fx, 'build').mockReturnValue([{ ...flake, x: 50, y: 50 }, { ...flake, x: 300, y: 50 }]);
  const draw = vi.spyOn(fx, 'draw').mockImplementation(() => undefined);
  const { container } = render(<><div data-glass="" /><SeasonFx season="winter" light={false} on={false} /></>);
  container.querySelector('[data-glass]')!.getBoundingClientRect = () => new DOMRect(0, 0, 100, 100);
  expect(draw).not.toHaveBeenCalled();
  render(<SeasonFx season="winter" light={false} on />);
  expect(draw.mock.calls.map((c) => c[5])).toEqual([1, 0]);
});
