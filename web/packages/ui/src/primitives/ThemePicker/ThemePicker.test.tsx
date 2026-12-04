import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ThemePicker } from './ThemePicker';

const options = [{ value: 'light', label: 'Светлая', icon: <i /> }, { value: 'night', label: 'Тёмная', icon: <i /> }, { value: 'amoled', label: 'AMOLED', icon: <i /> }] as const;

describe('ThemePicker', () => {
  it('группа переключателей; выбран текущий, индикатор стоит под ним', () => {
    const { container } = render(<ThemePicker aria-label="Тема" value="night" onValueChange={() => {}} options={options} />);
    expect(screen.getByRole('radio', { name: 'Тёмная' })).toBeChecked();
    expect((container.firstElementChild as HTMLElement).style.getPropertyValue('--i')).toBe('1');
  });

  it('выбор другой темы сообщает её значение, повторный клик по выбранной ничего не сбрасывает', async () => {
    const onChange = vi.fn();
    render(<ThemePicker aria-label="Тема" value="night" onValueChange={onChange} options={options} />);
    await userEvent.click(screen.getByRole('radio', { name: 'AMOLED' }));
    expect(onChange).toHaveBeenCalledWith('amoled');
    onChange.mockClear();
    await userEvent.click(screen.getByRole('radio', { name: 'Тёмная' }));
    expect(onChange).not.toHaveBeenCalled();
  });
});
