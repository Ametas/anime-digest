import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { Button } from '../Button';
import { Popover } from './Popover';

it('открывается своей кнопкой, забирает фокус, по Esc закрывается и возвращает его', async () => {
  render(<Popover label="Действия: Аня" trigger={<Button aria-label="Ещё">⋯</Button>}><Button>Убрать</Button></Popover>);
  expect(screen.queryByRole('dialog')).toBeNull();
  const trigger = screen.getByRole('button', { name: 'Ещё' });
  await userEvent.click(trigger);
  expect(screen.getByRole('dialog', { name: 'Действия: Аня' })).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Убрать' })).toHaveFocus();
  await userEvent.keyboard('{Escape}');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(trigger).toHaveFocus();
});
