import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, it } from 'vitest';
import { SearchField } from './SearchField';

function Demo() {
  const [value, setValue] = useState('');
  return <SearchField label="Поиск аниме" clearLabel="Очистить" shortcut="/" value={value} onValueChange={setValue} />;
}

describe('SearchField', () => {
  it('поле поиска; «×» появляется при тексте и очищает', async () => {
    render(<Demo />);
    const input = screen.getByRole('searchbox', { name: 'Поиск аниме' });
    expect(screen.queryByRole('button', { name: 'Очистить' })).toBeNull();
    await userEvent.type(input, 'фрирен');
    await userEvent.click(screen.getByRole('button', { name: 'Очистить' }));
    expect(input).toHaveValue('');
    expect(input).toHaveFocus();
  });

  it('клавиша «/» вне полей ввода переводит фокус в поле', async () => {
    render(<Demo />);
    await userEvent.keyboard('/');
    expect(screen.getByRole('searchbox')).toHaveFocus();
  });

  it('компактный вид (compact) работает так же: ввод и очистка', async () => {
    function Small() {
      const [value, setValue] = useState('');
      return <SearchField compact label="Поиск пользователя" clearLabel="Очистить" value={value} onValueChange={setValue} />;
    }
    render(<Small />);
    const input = screen.getByRole('searchbox', { name: 'Поиск пользователя' });
    await userEvent.type(input, '123');
    expect(input).toHaveValue('123');
    await userEvent.click(screen.getByRole('button', { name: 'Очистить' }));
    expect(input).toHaveValue('');
  });

  it('focusOnMount ставит курсор в поле при появлении', () => {
    render(<SearchField label="Поиск" clearLabel="Очистить" value="" onValueChange={() => {}} focusOnMount />);
    expect(screen.getByRole('searchbox', { name: 'Поиск' })).toHaveFocus();
  });
});
