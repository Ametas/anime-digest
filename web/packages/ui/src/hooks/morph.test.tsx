import { act, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { morph } from './morph';
import { useMedia } from './useMedia';

afterEach(() => { vi.restoreAllMocks(); Reflect.deleteProperty(document, 'startViewTransition'); });

it('morph: с «уменьшить движение» правит сразу, иначе внутри перехода браузера', () => {
  const start = vi.fn((update: () => void) => update());
  Object.assign(document, { startViewTransition: start });
  const update = vi.fn();
  morph(update);
  expect([update.mock.calls.length, start.mock.calls.length]).toEqual([1, 0]);
  vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: false } as MediaQueryList);
  morph(update);
  expect([update.mock.calls.length, start.mock.calls.length]).toEqual([2, 1]);
});

it('useMedia следит за шириной экрана', () => {
  let matches = false;
  let changed = () => {};
  vi.spyOn(window, 'matchMedia').mockImplementation(() => ({ get matches() { return matches; }, addEventListener: (_: string, f: () => void) => { changed = f; }, removeEventListener() {} }) as unknown as MediaQueryList);
  const Probe = () => <p>{useMedia('(max-width: 1px)') ? 'узкий' : 'широкий'}</p>;
  render(<Probe />);
  expect(screen.getByText('широкий')).toBeInTheDocument();
  matches = true;
  act(() => changed());
  expect(screen.getByText('узкий')).toBeInTheDocument();
});
