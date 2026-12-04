import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Chip } from './Chip';

describe('Chip', () => {
  it('кнопка с aria-pressed и счётчиком; нажатие меняет значение', async () => {
    const onChange = vi.fn();
    render(<Chip pressed={false} onPressedChange={onChange} count="3">Фрирен</Chip>);
    const chip = screen.getByRole('button', { name: 'Фрирен 3' });
    expect(chip).toHaveAttribute('aria-pressed', 'false');
    await userEvent.click(chip);
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it('включённый чип отдаёт обратное значение', async () => {
    const onChange = vi.fn();
    render(<Chip pressed onPressedChange={onChange}>Все</Chip>);
    await userEvent.click(screen.getByRole('button', { name: 'Все' }));
    expect(onChange).toHaveBeenCalledWith(false);
  });
});
