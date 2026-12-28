import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { Button } from '../Button';
import { SearchField } from '../SearchField';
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

it('на сенсорном экране поле внутри не забирает фокус: клавиатура закрыла бы панель', async () => {
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query === '(pointer: coarse)', addEventListener: () => {}, removeEventListener: () => {} }));
  render(<Popover size="wide" label="Жанры" trigger={<Button>Жанры</Button>}><SearchField label="Найти" clearLabel="Очистить" value="" onValueChange={() => {}} /></Popover>);
  await userEvent.click(screen.getByRole('button', { name: 'Жанры' }));
  expect(screen.getByRole('dialog', { name: 'Жанры' })).toHaveFocus();
  vi.unstubAllGlobals();
});
