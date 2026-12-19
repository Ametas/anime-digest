import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Appear } from './Appear';

type Callback = (entries: { isIntersecting: boolean }[]) => void;

describe('Appear', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('проявляется, когда блок попал в окно, и больше не следит', () => {
    let fire: Callback = () => {};
    const disconnect = vi.fn();
    vi.stubGlobal('matchMedia', () => ({ matches: false }));
    vi.stubGlobal('IntersectionObserver', class {
      constructor(cb: Callback) { fire = cb; }
      observe() {}
      disconnect = disconnect;
    });
    const onShown = vi.fn();
    render(<Appear delay={90} onShown={onShown}>текст</Appear>);
    const el = screen.getByText('текст');
    expect(el).not.toHaveAttribute('data-shown');
    expect(el.style.getPropertyValue('--delay')).toBe('90ms');
    act(() => fire([{ isIntersecting: true }]));
    expect(el).toHaveAttribute('data-shown');
    expect(onShown).toHaveBeenCalledOnce();
    expect(disconnect).toHaveBeenCalled();
  });

  it('без IntersectionObserver и при «уменьшить движение» виден сразу', () => {
    vi.stubGlobal('IntersectionObserver', undefined);
    render(<Appear>текст</Appear>);
    expect(screen.getByText('текст')).toHaveAttribute('data-shown');
  });
});
