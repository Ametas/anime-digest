import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Button } from './Button';

describe('Button', () => {
  it('это кнопка с типом button по умолчанию', () => {
    render(<Button>Сохранить</Button>);
    expect(screen.getByRole('button', { name: 'Сохранить' })).toHaveAttribute('type', 'button');
  });

  it('при загрузке не нажимается и сообщает о занятости', async () => {
    const onClick = vi.fn();
    render(<Button loading onClick={onClick}>Оплатить</Button>);
    const btn = screen.getByRole('button', { name: 'Оплатить' });
    expect(btn).toBeDisabled();
    expect(btn).toHaveAttribute('aria-busy', 'true');
    await userEvent.click(btn);
    expect(onClick).not.toHaveBeenCalled();
  });

  it('asChild рисует ссылку, а не кнопку', () => {
    render(<Button asChild><a href="/pro">Тариф</a></Button>);
    expect(screen.getByRole('link', { name: 'Тариф' })).toHaveAttribute('href', '/pro');
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('кнопка-растяжка строки (row) помечена и держит подпись в своём слое: сдвигается подпись, а не сама кнопка', () => {
    render(<Button variant="row">Название</Button>);
    const button = screen.getByRole('button', { name: 'Название' });
    expect(button).toHaveAttribute('data-row-link');
    expect(button.querySelector('[data-row-label]')).toHaveTextContent('Название');
  });

  it('плотная иконочная кнопка (iconSm) остаётся кнопкой с подписью', () => {
    render(<Button size="iconSm" aria-label="Дальше">→</Button>);
    expect(screen.getByRole('button', { name: 'Дальше' })).toBeInTheDocument();
  });

  it('обычная кнопка и row через asChild остаются без обёртки', () => {
    render(<><Button>Обычная</Button><Button asChild variant="row"><a href="/x">Ссылка</a></Button></>);
    expect(screen.getByRole('button', { name: 'Обычная' }).querySelector('[data-row-label]')).toBeNull();
    expect(screen.getByRole('link', { name: 'Ссылка' })).not.toHaveAttribute('data-row-link');
  });
});
