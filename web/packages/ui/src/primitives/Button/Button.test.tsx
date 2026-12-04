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
});
