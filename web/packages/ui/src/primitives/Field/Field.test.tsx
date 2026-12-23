import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Field } from './Field';

describe('Field', () => {
  it('подпись связана с полем, ошибка объявляется', async () => {
    const { rerender } = render(<Field label="Поиск" />);
    await userEvent.type(screen.getByRole('textbox', { name: 'Поиск' }), 'бебоп');
    expect(screen.getByRole('textbox', { name: 'Поиск' })).toHaveValue('бебоп');
    rerender(<Field label="Поиск" error="Слишком коротко" />);
    expect(screen.getByRole('alert')).toHaveTextContent('Слишком коротко');
    expect(screen.getByRole('textbox')).toHaveAccessibleDescription('Слишком коротко');
  });

  it('в режиме multiline это многострочное поле с той же подписью и ошибкой', async () => {
    render(<Field multiline label="Запрос" error="Слишком длинно" rows={3} />);
    const area = screen.getByRole('textbox', { name: 'Запрос' });
    expect(area.tagName).toBe('TEXTAREA');
    await userEvent.type(area, 'раз{Enter}два');
    expect(area).toHaveValue('раз\nдва');
    expect(area).toHaveAccessibleDescription('Слишком длинно');
  });

  it('autoGrow: высота идёт за текстом, ручного ресайза нет', async () => {
    render(<Field multiline autoGrow label="Сообщение" defaultValue="" />);
    const area = screen.getByRole('textbox', { name: 'Сообщение' });
    expect(area).toHaveAttribute('rows', '1');
    expect(area.className).toMatch(/grow/);
  });

  it('autoGrow: полоса прокрутки появляется, только когда текст не влез', () => {
    const size = vi.spyOn(HTMLTextAreaElement.prototype, 'scrollHeight', 'get').mockReturnValue(46);
    vi.spyOn(HTMLTextAreaElement.prototype, 'clientHeight', 'get').mockReturnValue(45);
    const { rerender } = render(<Field multiline autoGrow label="Сообщение" value="" onChange={() => {}} />);
    const area = screen.getByRole('textbox', { name: 'Сообщение' });
    expect(area.style.overflowY).toBe('hidden');
    size.mockReturnValue(400);
    rerender(<Field multiline autoGrow label="Сообщение" value="длинный текст" onChange={() => {}} />);
    expect(area.style.overflowY).toBe('auto');
    vi.restoreAllMocks();
  });
});
