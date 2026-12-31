import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Columns } from './Columns';

describe('Columns', () => {
  it('числа и подписи в списке', () => {
    render(<Columns aria-label="Оценки" items={[{ key: '9', label: '9', value: 2 }, { key: '10', label: '10', value: 2 }]} />);
    expect(screen.getByRole('list', { name: 'Оценки' })).toBeInTheDocument();
    expect(screen.getAllByRole('listitem')).toHaveLength(2);
  });

  it('своя подпись значения вместо числа', () => {
    render(<Columns aria-label="x" items={[{ key: 'a', label: 'а', value: 0.5, valueLabel: '50 центов' }]} />);
    expect(screen.getByText('50 центов')).toBeInTheDocument();
  });

  it('без данных столбики минимальной высоты', () => {
    const { container } = render(<Columns aria-label="x" items={[{ key: 'a', label: 'a', value: 0 }]} />);
    expect((container.querySelector('li > span[aria-hidden]') as HTMLElement).style.getPropertyValue('--v')).toBe('0.02');
  });

  it('высота отражает долю от наибольшего', () => {
    const { container } = render(<Columns aria-label="x" items={[{ key: 'a', label: 'a', value: 38 }, { key: 'b', label: 'b', value: 42 }]} />);
    const heights = [...container.querySelectorAll<HTMLElement>('li > span[aria-hidden]')].map((b) => b.style.getPropertyValue('--v'));
    expect(heights).toEqual(['0.9', '1']);
  });

  it('невысокий график без видимых подписей, но скринридер их читает', () => {
    render(<Columns bare aria-label="Регистрации" items={[{ key: 'a', label: '1 дек.', value: 3 }]} />);
    expect(screen.getByRole('list', { name: 'Регистрации' }).className).toMatch(/bare/);
    expect(screen.getByRole('listitem')).toHaveTextContent('31 дек.');
  });
});
