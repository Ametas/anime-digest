import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { DayTabs, DayTabsSkeleton } from './DayTabs';

const days = [
  { value: '2026-12-03', weekday: 'чт', number: '3', note: '0 серий' },
  { value: '2026-12-04', weekday: 'пт', number: '4', note: '2 серии', today: true },
];

describe('DayTabs', () => {
  it('вкладки-дни; сегодняшний отмечен, выбранный — активен', () => {
    render(<DayTabs aria-label="Неделя" days={days} value="2026-12-04" onValueChange={() => {}}>день</DayTabs>);
    const [first, second] = screen.getAllByRole('tab');
    expect(second).toHaveAttribute('aria-selected', 'true');
    expect(second).toHaveAttribute('aria-current', 'date');
    expect(first).not.toHaveAttribute('aria-current');
    expect(screen.getByRole('tab', { name: /пт 4 2 серии/ })).toBeInTheDocument();
    expect(screen.getByText('день')).toBeInTheDocument();
  });

  it('выбор дня сообщает его значение', async () => {
    const onChange = vi.fn();
    render(<DayTabs aria-label="Неделя" days={days} value="2026-12-04" onValueChange={onChange}>день</DayTabs>);
    await userEvent.click(screen.getByRole('tab', { name: /чт/ }));
    expect(onChange).toHaveBeenCalledWith('2026-12-03');
  });

  it('загрузка дня: деления сверх нормы добавляются, скринридер их не читает', () => {
    const loaded = days.map((d, i) => ({ ...d, load: { filled: i === 0 ? 1 : 4, total: 3 } }));
    render(<DayTabs aria-label="Неделя" days={loaded} value="2026-12-04" onValueChange={() => {}}>день</DayTabs>);
    const bars = screen.getAllByRole('tab').map((tab) => tab.querySelector('[aria-hidden="true"]:last-child')!);
    expect(bars.map((b) => [b.children.length, b.querySelectorAll('[data-on]').length])).toEqual([[3, 1], [4, 4]]);
  });

  it('заглушка недели — семь карточек, скрыта от скринридера', () => {
    const { container } = render(<DayTabsSkeleton />);
    expect(container.firstElementChild).toHaveAttribute('aria-hidden', 'true');
    expect(container.firstElementChild!.children).toHaveLength(7);
  });
});
