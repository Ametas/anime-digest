import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Columns } from './Columns';

describe('Columns', () => {
  it('числа и подписи в списке', () => {
    render(<Columns aria-label="Оценки" items={[{ key: '9', label: '9', value: 2 }, { key: '10', label: '10', value: 2 }]} />);
    expect(screen.getByRole('list', { name: 'Оценки' })).toBeInTheDocument();
    expect(screen.getAllByRole('listitem')).toHaveLength(2);
  });

  it('без данных столбики минимальной высоты', () => {
    const { container } = render(<Columns aria-label="x" items={[{ key: 'a', label: 'a', value: 0 }]} />);
    expect((container.querySelector('li > span[aria-hidden]') as HTMLElement).style.blockSize).toBe('2%');
  });
});
