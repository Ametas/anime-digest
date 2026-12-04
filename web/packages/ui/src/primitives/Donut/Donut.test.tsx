import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Donut } from './Donut';

describe('Donut', () => {
  it('легенда с подписями и числами, сумма в центре', () => {
    render(<Donut aria-label="Статусы" total="13" parts={[{ key: 'a', label: 'Смотрю', value: 5 }, { key: 'b', label: 'В планах', value: 3 }, { key: 'c', label: 'Брошено', value: 0 }]} />);
    expect(screen.getByRole('img', { name: 'Статусы' })).toHaveTextContent('13');
    expect(screen.getByText('Смотрю · 5')).toBeInTheDocument();
    expect(screen.getByText('Брошено · 0')).toBeInTheDocument();
  });

  it('сегменты рисуются только для ненулевых значений', () => {
    const { container } = render(<Donut aria-label="x" total="8" parts={[{ key: 'a', label: 'A', value: 5 }, { key: 'b', label: 'B', value: 0 }, { key: 'c', label: 'C', value: 3 }]} />);
    expect(container.querySelectorAll('circle')).toHaveLength(2);
  });
});
