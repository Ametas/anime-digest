import { render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { CompareTable } from './CompareTable';

describe('CompareTable', () => {
  it('таблица с заголовками столбцов и строк', () => {
    render(
      <CompareTable
        aria-label="Free и Pro"
        corner="Возможность"
        columns={[{ key: 'free', label: 'Free', highlight: true }, { key: 'pro', label: 'Pro' }]}
        rows={[{ key: 'a', label: 'Записей в дневнике', cells: ['300', 'без лимита'] }]}
      />,
    );
    const table = screen.getByRole('table', { name: 'Free и Pro' });
    expect(within(table).getByRole('columnheader', { name: 'Pro' })).toBeInTheDocument();
    const row = within(table).getByRole('row', { name: /Записей в дневнике/ });
    expect(within(row).getAllByRole('cell').map((c) => c.textContent)).toEqual(['300', 'без лимита']);
  });
});
