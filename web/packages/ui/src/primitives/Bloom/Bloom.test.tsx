import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Bloom } from './Bloom';

const petalScale = (svg: Element) => svg.querySelector('path')!.getAttribute('transform')!;

describe('Bloom', () => {
  it('декоративный: скрыт от скринридера, пять лепестков', () => {
    const { container } = render(<Bloom progress={0} />);
    const svg = container.querySelector('svg')!;
    expect(svg).toHaveAttribute('aria-hidden', 'true');
    expect(svg.querySelectorAll('path')).toHaveLength(5);
  });

  it('по мере progress раскрывается и поворачивается; за пределами 0…1 — как на краях', () => {
    const closed = render(<Bloom progress={0} />).container.querySelector('svg')!;
    const open = render(<Bloom progress={0.6} />).container.querySelector('svg')!;
    expect(petalScale(closed)).not.toBe(petalScale(open));
    expect(open.querySelector('g[transform^="rotate"]')).toHaveAttribute('transform', 'rotate(180)');
    const over = render(<Bloom progress={5} />).container.querySelector('svg')!;
    expect(over.querySelector('g[transform^="rotate"]')).toHaveAttribute('transform', 'rotate(300)');
  });
});
