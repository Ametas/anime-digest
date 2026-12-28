import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, it } from 'vitest';
import type { Period } from './period';
import { PeriodPicker } from './PeriodPicker';

const labels = { firstYear: 'Год слева', secondYear: 'Год справа', wholeYear: 'Весь год', earlier: 'Годом раньше', later: 'Годом позже' };

function Demo({ start = null }: { start?: Period | null }) {
  const [value, setValue] = useState<Period | null>(start);
  return (
    <>
      <PeriodPicker value={value} onValueChange={setValue} years={{ from: 1980, to: 2027 }} locale="ru" labels={labels} quarters={['Зима', 'Весна', 'Лето', 'Осень']} />
      <output>{value ? `${value.from}..${value.to}` : 'нет'}</output>
    </>
  );
}

const press = (name: string) => userEvent.click(screen.getByRole('button', { name }));
const value = () => screen.getByRole('status').textContent;

describe('PeriodPicker', () => {
  it('одно нажатие — один период, второе — диапазон в любую сторону, третье начинает заново', async () => {
    render(<Demo />);
    await press('Зима 2027');
    expect(value()).toBe('2027-01..2027-03');
    expect(screen.getByRole('button', { name: 'февраль 2027' })).toHaveAttribute('aria-pressed', 'true');
    await press('май 2026');
    expect(value()).toBe('2026-05..2027-03');
    expect(screen.getByRole('button', { name: 'Осень 2026' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Весна 2026' })).toHaveAttribute('aria-pressed', 'false');
    await press('Весь год 2026');
    expect(value()).toBe('2026-01..2026-12');
  });

  it('пока ничего не выбрано, открывается на текущем годе, а не на последнем', () => {
    render(<PeriodPicker value={null} onValueChange={() => {}} years={{ from: 1980, to: 2030 }} currentYear={2027} locale="ru" labels={labels} />);
    expect(screen.getByRole('combobox', { name: 'Год слева' })).toHaveTextContent('2026');
    expect(screen.getByRole('combobox', { name: 'Год справа' })).toHaveTextContent('2027');
    expect(screen.getByRole('button', { name: 'Годом позже' })).toBeEnabled();
  });

  it('повторное нажатие оставляет один период', async () => {
    render(<Demo />);
    await press('март 2027');
    await press('март 2027');
    expect(value()).toBe('2027-03..2027-03');
  });

  it('годы выбираются по отдельности и не меняются местами, стрелки упираются в края', async () => {
    render(<Demo start={{ from: '1995-04', to: '2005-06' }} />);
    expect(screen.getByRole('button', { name: 'апрель 1995' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'июнь 2005' })).toHaveAttribute('aria-pressed', 'true');
    await userEvent.click(screen.getByRole('combobox', { name: 'Год справа' }));
    await userEvent.keyboard('{End}{Enter}');
    expect(screen.getByRole('button', { name: 'июнь 1981' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'июнь 1980' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Годом раньше' })).toBeDisabled();
    await press('Годом позже');
    expect(screen.getByRole('button', { name: 'июнь 1982' })).toBeInTheDocument();
  });
});
