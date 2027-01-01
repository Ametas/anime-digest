import { screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { device, removeDevice } from '../../speech/fakeMicrophone';
import { button, type Call, open, preview, reply, row } from './testing';

const FINISH = 'Вот это финал! Давай ещё разок самую крутую сцену!';
const SILENCE = 'Эй, я ничего не слышу! Давай ещё раз, только громче!';
const saved = (over: Record<string, unknown> = {}) => reply(200, { title: { id: 101 }, progress: 28, status: 'completed', rating: 9, updated_at: 'v2', completed_now: true, ...over });
const two = preview({ rows: [row(), row({ id: 'r2', title_id: 2, display_name: 'Битва' })] });
const second = (call: Call) => call.path.endsWith('/2');

afterEach(() => { vi.unstubAllGlobals(); removeDevice(); });

describe('реплика маскота в окне команд', () => {
  it.each([
    ['оценка 9', { rating: 9 }, true],
    ['оценка 8', { rating: 8 }, false],
    ['без оценки', { rating: null }, false],
    ['досмотрено раньше', { completed_now: false }, false],
  ])('финал: %s', async (_, over, speaks) => {
    const { user, say } = await open([preview()], { write: () => saved(over) });
    await say('фраза');
    await user.click(await button('Записать 1 тайтл'));
    await screen.findByText('Записано');
    await waitFor(() => expect(screen.queryByText(FINISH) != null).toBe(speaks));
  });

  it('одна реплика за открытие: следующая команда её убирает и новой не вызывает', async () => {
    const { user, say } = await open([preview(), preview()], { write: () => saved() });
    await say('фраза');
    await user.click(await button('Записать 1 тайтл'));
    expect(await screen.findByText(FINISH)).toBeInTheDocument();
    await say('ещё');
    await user.click(await button('Записать 1 тайтл'));
    await screen.findByText('Записано');
    expect(screen.queryByText(FINISH)).toBeNull();
  });

  it('частичный успех и ошибка: маскот молчит', async () => {
    const { user, say } = await open([two], { write: (call) => (second(call) ? reply(422, { status: 422, code: 'invalid' }) : saved()) });
    await say('фраза');
    await user.click(await button('Записать 2 тайтла'));
    expect(await button('Исправить')).toBeEnabled();
    expect(screen.queryByText(FINISH)).toBeNull();
  });

  it('тишина: сначала штатное сообщение, реплика уходит со следующей записью и не повторяется', async () => {
    device();
    const { user } = await open([], { hear: () => reply(200, { text: '' }) });
    await user.click(await button('Сказать команду'));
    await user.click(await button('Остановить и распознать'));
    expect(await screen.findByText(SILENCE)).toBeInTheDocument();
    expect(screen.getByRole('alert')).toHaveTextContent('Речь не распознана');
    await user.click(await button('Сказать команду'));
    await user.click(await button('Остановить и распознать'));
    expect(await screen.findByRole('alert')).toHaveTextContent('Речь не распознана');
    expect(screen.queryByText(SILENCE)).toBeNull();
  });

  it('сбой распознавания — не тишина', async () => {
    device();
    const { user } = await open([], { hear: () => reply(503, { status: 503, code: 'unavailable' }) });
    await user.click(await button('Сказать команду'));
    await user.click(await button('Остановить и распознать'));
    await screen.findByRole('alert');
    expect(screen.queryByText(SILENCE)).toBeNull();
  });
});
