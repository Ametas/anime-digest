import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Bars } from './Bars';

describe('Bars', () => {
  it('показывает подпись и значение каждой строки; полоса не попадает в дерево доступности', () => {
    const { container } = render(<Bars aria-label="Жанры" items={[{ key: 'a', label: 'Комедия', value: 4 }, { key: 'b', label: 'Драма', value: 2, valueLabel: '2 шт.' }]} />);
    expect(screen.getByRole('list', { name: 'Жанры' })).toBeInTheDocument();
    expect(screen.getAllByRole('listitem')).toHaveLength(2);
    expect(screen.getByText('Комедия')).toBeInTheDocument();
    expect(screen.getByText('2 шт.')).toBeInTheDocument();
    expect(container.querySelectorAll('[aria-hidden="true"]')).toHaveLength(2);
  });

  it('ширина полосы — доля от наибольшего или от заданного max; нули не делят на ноль', () => {
    const { container, rerender } = render(<Bars items={[{ key: 'a', label: 'a', value: 4 }, { key: 'b', label: 'b', value: 2 }]} />);
    const widths = () => [...container.querySelectorAll<HTMLElement>('li [aria-hidden] > span')].map((e) => e.style.inlineSize);
    expect(widths()).toEqual(['100%', '50%']);
    rerender(<Bars max={8} items={[{ key: 'a', label: 'a', value: 4 }]} />);
    expect(widths()).toEqual(['50%']);
    rerender(<Bars items={[{ key: 'a', label: 'a', value: 0 }]} />);
    expect(widths()).toEqual(['0%']);
  });
});
