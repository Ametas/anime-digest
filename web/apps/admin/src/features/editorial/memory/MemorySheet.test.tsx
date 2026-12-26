import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../../test-utils';
import { MemorySheet } from './MemorySheet';
import type { MascotMemory } from './useMemory';

afterEach(() => vi.unstubAllGlobals());

const memory: MascotMemory = {
  days: 6, answers: 1, answers_limit: 5,
  posts: [
    { message_id: 41, author: 'kai', topic: 'Новости', day: '2026-12-21', text: 'Смотрю всё залпом!', answered_by: null, forgotten: false, reaction: { author: 'rei', text: 'План был другой.' } },
    { message_id: 40, author: 'yuki', topic: 'Мысли вслух', day: '2026-12-20', text: 'Помню первую серию.', answered_by: 'aya', forgotten: true, reaction: null },
  ],
  mascots: [{ mascot: 'aya', next: 41, remarks: ['Чай остыл.'], reactions: [], size: 740 }, { mascot: 'kai', next: null, remarks: [], reactions: ['Погнали!'], size: 0 }],
};

it('видно, что получит каждый маскот, а лишний пост можно забыть', async () => {
  const calls = stubApi((c) => ({ body: c.method === 'POST' ? { ...memory, posts: [{ ...memory.posts[0], forgotten: true }] } : memory }));
  await renderApp(<MemorySheet channel="anime" open onOpenChange={() => {}} />);
  const aya = within(await screen.findByRole('listitem', { name: 'Ая' }));
  expect(aya.getByText('+740 знаков к запросу')).toBeInTheDocument();
  expect(aya.getByText('Может ответить на пост: Кай, «Новости».')).toBeInTheDocument();
  expect(aya.getByText('Чай остыл.')).toBeInTheDocument();
  expect(within(screen.getByRole('listitem', { name: 'Кай' })).getByText(/Отвечать не на что/)).toBeInTheDocument();
  expect(screen.getByRole('figure')).toHaveTextContent('План был другой.— Рэй');
  expect(screen.getByText('ответ: Ая')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: /^Вспомнить пост: Юки/ })).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: /^Забыть пост: Кай/ }));
  expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ message_id: 41, forgotten: true });
  expect(await screen.findByRole('button', { name: /^Вспомнить пост: Кай/ })).toBeInTheDocument();
});
