import { act, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { AutoHeight } from './AutoHeight';

describe('AutoHeight', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('высота внешнего блока следует за измеренным содержимым', () => {
    let fire = () => {};
    vi.stubGlobal('ResizeObserver', class {
      constructor(cb: () => void) { fire = cb; }
      observe() {}
      disconnect() {}
    });
    const { container } = render(<AutoHeight>текст</AutoHeight>);
    const outer = container.firstElementChild as HTMLElement;
    const inner = screen.getByText('текст');
    Object.defineProperty(inner, 'offsetHeight', { configurable: true, value: 120 });
    act(() => fire());
    expect(outer.style.height).toBe('120px');
  });

  it('без ResizeObserver высота обычная', () => {
    vi.stubGlobal('ResizeObserver', undefined);
    const { container } = render(<AutoHeight>текст</AutoHeight>);
    expect((container.firstElementChild as HTMLElement).style.height).toBe('');
  });
});
