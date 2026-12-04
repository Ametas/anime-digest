import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { setEntryPoint, tiltOf, usePointerEffects } from './usePointerEffects';

function Probe() {
  usePointerEffects();
  return <><button data-rad>радиальная</button><div data-tilt data-testid="card" /></>;
}

describe('наклон и точка входа', () => {
  it('наклон: ноль в центре, ±6° у краёв', () => {
    const rect = { left: 0, top: 0, width: 100, height: 200 };
    expect(tiltOf(rect, 50, 100)).toEqual({ ry: 0, rx: 0 });
    expect(tiltOf(rect, 100, 0)).toEqual({ ry: 6, rx: 6 });
    expect(tiltOf(rect, 0, 200)).toEqual({ ry: -6, rx: -6 });
  });

  it('точка входа записывается в координатах элемента', () => {
    const el = document.createElement('button');
    el.getBoundingClientRect = () => ({ left: 10, top: 20, width: 0, height: 0, right: 0, bottom: 0, x: 0, y: 0, toJSON: () => ({}) });
    setEntryPoint(el, 25, 50);
    expect(el.style.getPropertyValue('--x')).toBe('15px');
    expect(el.style.getPropertyValue('--y')).toBe('30px');
  });
});

afterEach(() => vi.unstubAllGlobals());

describe('usePointerEffects', () => {
  it('вход курсора в [data-rad] задаёт --x и --y, мышь над [data-tilt] — наклон', () => {
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: false, media: query, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false }));
    render(<Probe />);
    fireEvent.pointerOver(screen.getByRole('button'), { clientX: 5, clientY: 7 });
    expect(screen.getByRole('button').style.getPropertyValue('--x')).toBe('5px');
    const card = screen.getByTestId('card');
    card.getBoundingClientRect = () => ({ left: 0, top: 0, width: 100, height: 100, right: 100, bottom: 100, x: 0, y: 0, toJSON: () => ({}) });
    fireEvent.pointerMove(card, { clientX: 100, clientY: 50, pointerType: 'mouse' });
    expect(card.style.getPropertyValue('--ry')).toBe('6.00deg');
  });
});
