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
    expect(container.querySelectorAll('svg path')).toHaveLength(2);
  });

  it('сегменты идут встык: каждый начинается там, где кончился прошлый, последний приходит в начало', () => {
    const values = [6, 21, 67, 8, 13];
    const { container } = render(<Donut aria-label="x" total="115" parts={values.map((value) => ({ key: String(value), label: value, value }))} />);
    const edges = [...container.querySelectorAll('svg path')].map((p) => /^M([\d. ]+)A.* 1 ([\d. ]+)L/.exec(p.getAttribute('d')!)!);
    edges.forEach((e, i) => expect(e[2]).toBe(edges[(i + 1) % edges.length]![1]));
  });

  it('единственный статус занимает весь круг', () => {
    const { container } = render(<Donut aria-label="x" total="4" parts={[{ key: 'a', label: 'A', value: 4 }]} />);
    expect(container.querySelector('svg path')!.getAttribute('d')!.match(/Z/g)).toHaveLength(2);
  });
});
