import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Heatmap, levelOf } from './Heatmap';

describe('levelOf', () => {
  it('ноль — пусто, остальное — доля от максимума от 1 до 4', () => {
    expect(levelOf(0, 10)).toBe(0);
    expect(levelOf(1, 10)).toBe(1);
    expect(levelOf(5, 10)).toBe(2);
    expect(levelOf(10, 10)).toBe(4);
    expect(levelOf(3, 0)).toBe(0);
  });
});

describe('Heatmap', () => {
  const cells = Array.from({ length: 14 }, (_, i) => ({ key: String(i), value: i === 3 ? 5 : 0, title: `день ${i}` }));

  it('одна картинка с описанием; клетки по числу дней, легенда на месте', () => {
    const { container } = render(<Heatmap aria-label="Активность: 5 серий за 2 недели" cells={cells} legend={{ less: 'меньше', more: 'больше' }} rowLabels={['пн', '', 'ср', '', 'пт', '', '']} monthLabels={[{ column: 0, label: 'дек' }]} />);
    expect(screen.getByRole('img', { name: 'Активность: 5 серий за 2 недели' })).toBeInTheDocument();
    expect(container.querySelectorAll('i[title]')).toHaveLength(14);
    expect(screen.getByText('меньше', { exact: false })).toBeInTheDocument();
  });

  it('самая активная клетка получает высший уровень', () => {
    const { container } = render(<Heatmap aria-label="x" cells={cells} />);
    const hot = container.querySelector('i[title="день 3"]')!;
    expect(hot.className).toContain('l4');
  });
});
