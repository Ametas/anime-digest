import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { StackedDays } from './StackedDays';

const days = [
  { key: 'a', label: '1', title: 'первое', values: [3, 1] },
  { key: 'b', label: '2', title: 'второе', values: [0, 0] },
  { key: 'c', label: '3', title: 'третье', values: [5, 7] },
];

function show() {
  const { container } = render(<StackedDays aria-label="Посетители" series={['Свои', 'Гости']} days={days} />);
  const chart = screen.getByRole('img', { name: 'Посетители' });
  const plot = chart.children[1]!;
  return { container, caption: chart.querySelector('figcaption')!, plot };
}

describe('StackedDays', () => {
  it('без указателя показывает последний день, под указателем выбранный', () => {
    const { caption, plot } = show();
    expect(caption).toHaveTextContent('третьеСвои 5Гости 712');
    fireEvent.pointerEnter(plot.children[0]!);
    expect(caption).toHaveTextContent('первоеСвои 3Гости 1');
    fireEvent.pointerLeave(plot);
    expect(caption).toHaveTextContent('третье');
  });

  it('пустой день остаётся местом без столбика', () => {
    const { plot } = show();
    expect(plot.children).toHaveLength(3);
    expect(plot.children[1]!.children).toHaveLength(0);
  });
});
