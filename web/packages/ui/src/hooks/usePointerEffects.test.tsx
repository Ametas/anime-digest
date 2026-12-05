import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { setEntryPoint, usePointerEffects } from './usePointerEffects';

function Probe() {
  usePointerEffects();
  return <button data-rad>радиальная</button>;
}

describe('точка входа', () => {
  it('точка входа записывается в координатах элемента', () => {
    const el = document.createElement('button');
    el.getBoundingClientRect = () => ({ left: 10, top: 20, width: 0, height: 0, right: 0, bottom: 0, x: 0, y: 0, toJSON: () => ({}) });
    setEntryPoint(el, 25, 50);
    expect(el.style.getPropertyValue('--x')).toBe('15px');
    expect(el.style.getPropertyValue('--y')).toBe('30px');
  });
});

describe('usePointerEffects', () => {
  it('вход курсора в [data-rad] задаёт --x и --y', () => {
    render(<Probe />);
    fireEvent.pointerOver(screen.getByRole('button'), { clientX: 5, clientY: 7 });
    expect(screen.getByRole('button').style.getPropertyValue('--x')).toBe('5px');
  });
});
