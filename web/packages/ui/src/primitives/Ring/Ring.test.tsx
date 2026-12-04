import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Ring } from './Ring';

describe('Ring', () => {
  it('картинка с читаемым значением и числом в центре', () => {
    render(<Ring value={0.92} aria-label="9,2 из 10">9,2</Ring>);
    expect(screen.getByRole('img', { name: '9,2 из 10' })).toHaveTextContent('9,2');
  });

  it('дуга ограничена кольцом: значение вне 0..1 обрезается', () => {
    const { container } = render(<Ring value={3} aria-label="x">x</Ring>);
    const arc = container.querySelectorAll('circle')[1]!;
    const [on, total] = arc.getAttribute('stroke-dasharray')!.split(' ').map(Number);
    expect(on).toBeCloseTo(total!, 3);
  });
});
