import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Segmented } from './Segmented';

const options = [{ value: 'free', label: 'Free' }, { value: 'pro', label: 'Pro' }] as const;

describe('Segmented', () => {
  it('выбирает вариант и не даёт снять выбор повторным кликом', async () => {
    const onChange = vi.fn();
    render(<Segmented aria-label="Тариф" value="free" onValueChange={onChange} options={options} />);
    await userEvent.click(screen.getByRole('radio', { name: 'Pro' }));
    expect(onChange).toHaveBeenCalledWith('pro');
    onChange.mockClear();
    await userEvent.click(screen.getByRole('radio', { name: 'Free' }));
    expect(onChange).not.toHaveBeenCalled();
  });

  it('вариант pills работает так же и остаётся группой переключателей', async () => {
    const onChange = vi.fn();
    render(<Segmented variant="pills" aria-label="Статус" value="free" onValueChange={onChange} options={options} />);
    expect(screen.getByRole('radiogroup', { name: 'Статус' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('radio', { name: 'Pro' }));
    expect(onChange).toHaveBeenCalledWith('pro');
  });
});
