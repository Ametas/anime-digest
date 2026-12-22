import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { Select, type SelectOption } from './Select';

const options: SelectOption[] = [{ value: 'a', label: 'Комедия' }, { value: 'b', label: 'Драма' }, { value: 'c', label: 'Фэнтези' }, { value: 'd', label: 'Экшен' }];

function Controlled({ items = options, onChange = () => {} }: { items?: SelectOption[]; onChange?: (v: string) => void }) {
  const [value, setValue] = useState(items[0]!.value);
  return <Select label="Жанр" options={items} value={value} onValueChange={(v) => { setValue(v); onChange(v); }} />;
}

describe('Select', () => {
  it('комбобокс с подписью и текущим значением; список закрыт', () => {
    render(<Controlled />);
    const box = screen.getByRole('combobox', { name: 'Жанр' });
    expect(box).toHaveTextContent('Комедия');
    expect(box).toHaveAttribute('aria-expanded', 'false');
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('нажатие открывает список, выбор пункта сообщает значение и закрывает', async () => {
    const onChange = vi.fn();
    render(<Controlled onChange={onChange} />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Жанр' }));
    expect(screen.getByRole('listbox', { name: 'Жанр' })).toBeInTheDocument();
    expect(screen.getByRole('option', { name: 'Комедия' })).toHaveAttribute('aria-selected', 'true');
    await userEvent.click(screen.getByRole('option', { name: 'Фэнтези' }));
    expect(onChange).toHaveBeenCalledWith('c');
    expect(screen.getByRole('combobox', { name: 'Жанр' })).toHaveTextContent('Фэнтези');
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('клавиатура: стрелки двигают активный пункт, Enter выбирает, Escape закрывает', async () => {
    const onChange = vi.fn();
    render(<Controlled onChange={onChange} />);
    screen.getByRole('combobox', { name: 'Жанр' }).focus();
    await userEvent.keyboard('{ArrowDown}');
    const box = screen.getByRole('combobox', { name: 'Жанр' });
    expect(box).toHaveAttribute('aria-expanded', 'true');
    await userEvent.keyboard('{ArrowDown}{ArrowDown}');
    expect(box.getAttribute('aria-activedescendant')).toBe(screen.getByRole('option', { name: 'Фэнтези' }).id);
    await userEvent.keyboard('{Enter}');
    expect(onChange).toHaveBeenCalledWith('c');
    await userEvent.keyboard('{ArrowDown}{Escape}');
    expect(screen.queryByRole('listbox')).toBeNull();
    expect(onChange).toHaveBeenCalledTimes(1);
  });

  it('набор букв ищет пункт по началу названия', async () => {
    const onChange = vi.fn();
    render(<Controlled onChange={onChange} />);
    screen.getByRole('combobox', { name: 'Жанр' }).focus();
    await userEvent.keyboard('э{Enter}');
    expect(onChange).toHaveBeenCalledWith('d');
  });

  it('виртуализация: в дереве только окно пунктов, а не вся тысяча', async () => {
    const many = Array.from({ length: 2000 }, (_, i) => ({ value: String(i), label: `Тайтл ${i}` }));
    render(<Controlled items={many} />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Жанр' }));
    const rendered = screen.getAllByRole('option');
    expect(rendered.length).toBeGreaterThan(0);
    expect(rendered.length).toBeLessThan(60);
    expect(rendered[0]).toHaveAttribute('aria-setsize', '2000');
  });

  it('ширину списка задаёт самое длинное название, даже если его нет в окне', async () => {
    const long = 'Очень длинное название в самом конце списка';
    const many = [...Array.from({ length: 500 }, (_, i) => ({ value: String(i), label: `Тайтл ${i}` })), { value: 'long', label: long }];
    render(<Controlled items={many} />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Жанр' }));
    expect(screen.queryByRole('option', { name: long })).toBeNull();
    expect(screen.getByText(long)).toBeInTheDocument();
  });

  it('недоступный список не открывается', async () => {
    render(<Select label="Жанр" options={options} value="a" onValueChange={() => {}} disabled />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Жанр' }));
    expect(screen.queryByRole('listbox')).toBeNull();
  });

  it('подпись можно скрыть визуально, но не убрать', () => {
    render(<Select label="Сортировка" hideLabel options={options} value="a" onValueChange={() => {}} />);
    expect(screen.getByRole('combobox', { name: 'Сортировка' })).toBeInTheDocument();
  });
});
