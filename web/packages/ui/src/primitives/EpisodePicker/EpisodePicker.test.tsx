import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { EpisodePicker } from './EpisodePicker';

const labels = { zero: 'С нуля', last: 'Все серии', group: 'Выбор серии', slider: 'Серия', episode: (n: number) => `Серия ${n}`, minus10: '−10', plus10: '+10' };

describe('EpisodePicker', () => {
  it('короткий сериал — сетка серий: нажатие ставит прогресс ровно на серию, текущая отмечена', async () => {
    const onValueChange = vi.fn();
    render(<EpisodePicker value={3} max={12} onValueChange={onValueChange} labels={labels} />);
    expect(screen.getByRole('button', { name: 'Серия 3' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Серия 4' })).toHaveAttribute('aria-pressed', 'false');
    await userEvent.click(screen.getByRole('button', { name: 'Серия 9' }));
    expect(onValueChange).toHaveBeenCalledWith(9);
  });

  it('«С нуля» сбрасывает прогресс, «Все серии» ставит последнюю; на краях кнопки выключены', async () => {
    const onValueChange = vi.fn();
    const { rerender } = render(<EpisodePicker value={5} max={12} onValueChange={onValueChange} labels={labels} />);
    await userEvent.click(screen.getByRole('button', { name: 'С нуля' }));
    expect(onValueChange).toHaveBeenLastCalledWith(0);
    await userEvent.click(screen.getByRole('button', { name: 'Все серии' }));
    expect(onValueChange).toHaveBeenLastCalledWith(12);
    rerender(<EpisodePicker value={0} max={12} onValueChange={onValueChange} labels={labels} />);
    expect(screen.getByRole('button', { name: 'С нуля' })).toBeDisabled();
    rerender(<EpisodePicker value={12} max={12} onValueChange={onValueChange} labels={labels} />);
    expect(screen.getByRole('button', { name: 'Все серии' })).toBeDisabled();
  });

  it('длинный сериал — ползунок и «−10 / +10», значения не выходят за границы', async () => {
    const onValueChange = vi.fn();
    render(<EpisodePicker value={95} max={100} onValueChange={onValueChange} labels={labels} />);
    expect(screen.getByRole('slider', { name: 'Серия' })).toHaveValue('95');
    expect(screen.queryByRole('button', { name: 'Серия 3' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: '+10' }));
    expect(onValueChange).toHaveBeenLastCalledWith(100);
    await userEvent.click(screen.getByRole('button', { name: '−10' }));
    expect(onValueChange).toHaveBeenLastCalledWith(85);
  });

  it('недоступный выбор не нажимается', async () => {
    const onValueChange = vi.fn();
    render(<EpisodePicker value={1} max={12} disabled onValueChange={onValueChange} labels={labels} />);
    await userEvent.click(screen.getByRole('button', { name: 'Серия 5' }));
    expect(onValueChange).not.toHaveBeenCalled();
  });

  it('невышедшие серии показаны, но не нажимаются; «Все серии» ставит последнюю вышедшую', async () => {
    const onValueChange = vi.fn();
    render(<EpisodePicker value={3} max={12} available={9} onValueChange={onValueChange} labels={{ ...labels, unaired: (n) => `Серия ${n}: ещё не вышла` }} />);
    const future = screen.getByRole('button', { name: 'Серия 10: ещё не вышла' });
    expect(future).toBeDisabled();
    expect(future).toHaveAttribute('data-unaired');
    await userEvent.click(future);
    expect(onValueChange).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: 'Серия 9' })).toBeEnabled();
    await userEvent.click(screen.getByRole('button', { name: 'Все серии' }));
    expect(onValueChange).toHaveBeenLastCalledWith(9);
  });
});
