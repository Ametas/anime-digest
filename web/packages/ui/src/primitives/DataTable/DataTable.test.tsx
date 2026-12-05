import { render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { DataTable } from './DataTable';

describe('DataTable', () => {
  it('таблица с заголовками столбцов и ячейками по строкам', () => {
    render(
      <DataTable
        aria-label="Платежи"
        columns={[{ key: 'when', label: 'Когда' }, { key: 'sum', label: 'Сумма', numeric: true }]}
        rows={[{ key: '1', cells: ['5 дек', '299'] }, { key: '2', cells: ['4 дек', '99'], dim: true }]}
      />,
    );
    const table = screen.getByRole('table', { name: 'Платежи' });
    expect(within(table).getByRole('columnheader', { name: 'Сумма' })).toBeInTheDocument();
    const rows = within(table).getAllByRole('row');
    expect(rows).toHaveLength(3);
    expect(within(rows[1]!).getAllByRole('cell').map((c) => c.textContent)).toEqual(['5 дек', '299']);
  });
});
