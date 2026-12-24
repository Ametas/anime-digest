import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useGestureHint } from './useGestureHint';

const touch = (coarse: boolean) => vi.stubGlobal('matchMedia', (query: string) => ({ matches: coarse && query.includes('coarse') }));
/** Открыть, посмотреть, показана ли подсказка, закрыть. */
function openOnce() {
  const { result, rerender } = renderHook(({ open }) => useGestureHint('sheet', open), { initialProps: { open: false } });
  rerender({ open: true });
  const { shown, learned } = result.current;
  rerender({ open: false });
  expect(result.current.shown).toBe(false);
  return { shown, learned };
}

beforeEach(() => localStorage.clear());
afterEach(() => vi.unstubAllGlobals());

describe('подсказка о жесте', () => {
  it('показывается дважды и больше не мешает', () => {
    touch(true);
    expect([openOnce().shown, openOnce().shown, openOnce().shown]).toEqual([true, true, false]);
  });

  it('после первого же жеста пропадает', () => {
    touch(true);
    const { learned } = openOnce();
    act(learned);
    expect(openOnce().shown).toBe(false);
  });

  it('с мышью подсказки нет', () => {
    touch(false);
    expect(openOnce().shown).toBe(false);
  });
});
