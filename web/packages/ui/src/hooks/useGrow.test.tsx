import { render } from '@testing-library/react';
import { useRef } from 'react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGrow } from './useGrow';

let resized: () => void;
const animate = vi.fn();
let last: { playState: string; cancel: () => void; onfinish: (() => void) | null };
let height = 300;

function Box({ when }: { when?: () => boolean }) {
  const outer = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  useGrow(outer, inner, when);
  return <div ref={outer} data-testid="box"><div ref={inner} /></div>;
}

beforeEach(() => {
  height = 300;
  // в тестах по умолчанию просят «уменьшить движение»
  vi.spyOn(window, 'matchMedia').mockReturnValue(window.matchMedia('all'));
  vi.stubGlobal('ResizeObserver', class { constructor(cb: () => void) { resized = cb; } observe() {} disconnect() {} });
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(() => height);
  HTMLElement.prototype.animate = animate.mockImplementation(() => { last = { playState: 'running', cancel: vi.fn(), onfinish: null }; return last; });
});
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); animate.mockReset(); Reflect.deleteProperty(HTMLElement.prototype, 'animate'); });

it('при появлении растёт от нуля, потом — на прибавку, и по окончании ничего не прячет', () => {
  const { getByTestId } = render(<Box />);
  expect(animate.mock.calls[0]![0]).toEqual({ height: ['0px', '300px'] });
  expect(getByTestId('box')).toHaveAttribute('data-growing');
  last.playState = 'finished';
  last.onfinish!();
  expect(getByTestId('box')).not.toHaveAttribute('data-growing');
  // высота та же: лишних запусков нет
  resized();
  expect(animate).toHaveBeenCalledTimes(1);
  height = 350;
  resized();
  expect(animate.mock.calls[1]![0]).toEqual({ height: ['300px', '350px'] });
});

it('там, где расти не нужно, стоит на месте', () => {
  render(<Box when={() => false} />);
  expect(animate).not.toHaveBeenCalled();
});
