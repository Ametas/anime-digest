import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ThemePicker } from './ThemePicker';

const options = [{ value: 'light', label: 'Светлая' }, { value: 'night', label: 'Тёмная' }, { value: 'amoled', label: 'AMOLED' }] as const;

describe('ThemePicker', () => {
  it('группа переключателей; выбран текущий, у каждого образца свои цвета', () => {
    const { container } = render(<ThemePicker aria-label="Тема" season="winter" value="night" onValueChange={() => {}} options={options} />);
    expect(screen.getByRole('radio', { name: 'Тёмная' })).toBeChecked();
    expect([...container.querySelectorAll<HTMLElement>('[data-look-preview]')].map((el) => `${el.dataset.look} ${el.dataset.season}`)).toEqual(['light winter', 'night winter', 'amoled winter']);
  });

  it('выбор другой темы сообщает её значение, повторный клик по выбранной ничего не сбрасывает', async () => {
    const onChange = vi.fn();
    render(<ThemePicker aria-label="Тема" season="winter" value="night" onValueChange={onChange} options={options} />);
    await userEvent.click(screen.getByRole('radio', { name: 'AMOLED' }));
    expect(onChange).toHaveBeenCalledWith('amoled');
    onChange.mockClear();
    await userEvent.click(screen.getByRole('radio', { name: 'Тёмная' }));
    expect(onChange).not.toHaveBeenCalled();
  });
});
