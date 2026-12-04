import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Select } from './Select';

const options = [{ value: 'a', label: 'Первый' }, { value: 'b', label: 'Второй' }];

describe('Select', () => {
  it('подписан и находится по роли', () => {
    render(<Select label="Жанр" options={options} value="a" onValueChange={() => {}} />);
    expect(screen.getByRole('combobox', { name: 'Жанр' })).toHaveValue('a');
  });

  it('сообщает выбранное значение', async () => {
    const onValueChange = vi.fn();
    render(<Select label="Жанр" options={options} value="a" onValueChange={onValueChange} />);
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Жанр' }), 'b');
    expect(onValueChange).toHaveBeenCalledWith('b');
  });

  it('подпись можно скрыть визуально, но не убрать', () => {
    render(<Select label="Сортировка" hideLabel options={options} value="a" onValueChange={() => {}} />);
    expect(screen.getByLabelText('Сортировка')).toBeInTheDocument();
  });
});
