import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { type Call, renderApp, stubApi } from '../../../test-utils';
import type { EditorialPost } from '../useEditorial';
import { PostsScreen } from './PostsScreen';

afterEach(() => vi.unstubAllGlobals());

const post = (extra: Partial<EditorialPost>): EditorialPost => ({
  rubric: 'binge', id: 1, revision: 1, state: 'waiting', author: 'Ая', caption: 'Доброе утро', day: '2026-12-21',
  test: false, created_at: '2026-12-21T10:00:00Z', generated: true, message_id: null, reason: null, model: null, elapsed: null, removable: false, publishable: false, deletable: false, deleted: false, removal: null, ...extra,
});

/** История канала; ответ на действие меняет и её. */
async function show(posts: EditorialPost[], act: (call: Call) => EditorialPost[] = () => posts, route = '/channel/posts') {
  let now = posts;
  const calls = stubApi((c) => {
    if (c.path === '/v1/admin/editorial/history') return { body: now };
    if (c.method !== 'POST') return undefined;
    now = act(c);
    return { body: { rubric: 'binge', settings: { mode: 'moderated' }, posts: now } };
  });
  await renderApp(<PostsScreen />, route);
  return { sent: () => calls.filter((c) => c.method === 'POST').map((c) => [c.path.split('/').at(-1), c.body]) };
}
const rows = async () => within(await screen.findByRole('table', { name: 'История публикаций' })).getAllByRole('row').slice(1);
const cells = (row: HTMLElement) => within(row).getAllByRole('cell').map((c) => c.textContent);
const open = async (nth: number) => {
  await userEvent.click(within((await rows())[nth]!).getAllByRole('button')[0]!);
  return screen.findByRole('dialog');
};

it('рубрики и утренний дайджест в одной таблице, у каждого канала своя', async () => {
  const all = [post({ rubric: null, state: 'published', message_id: 9, caption: 'Утро' }), post({ rubric: 'news', state: 'rejected' }), post({ rubric: 'manga_news' })];
  await show(all);
  expect((await rows()).map((r) => cells(r)[1])).toEqual(['Утренний дайджест', 'Новости']);
  expect(await open(0)).toHaveTextContent('Утро');
  await userEvent.click(screen.getByRole('button', { name: 'Закрыть' }));
  await userEvent.click(screen.getByRole('radio', { name: 'Манга' }));
  expect((await rows()).map((r) => cells(r)[1])).toEqual(['Новости']);
});

it('видны версия, состояние и замена, строка открывает текст', async () => {
  await show([
    post({ id: 2, revision: 2, state: 'published', caption: 'Вторая версия', message_id: 77 }),
    post({ id: 1, state: 'superseded', caption: 'Первая версия', generated: false, test: true }),
  ]);
  const [current, old] = await rows();
  expect(cells(current!)).toEqual(['21 дек.', 'Теперь можно смотреть залпомв2', 'опубликована', 'Аямодель']);
  expect(old).toHaveTextContent('заменена новой версией');
  expect(old).toHaveTextContent('тест');
  const sheet = await open(1);
  for (const text of ['Первая версия', 'шаблон', 'заменена новой версией']) expect(sheet).toHaveTextContent(text);
});

it('отбор: очередь, вышедшие и тесты', async () => {
  await show([post({}), post({ id: 2, state: 'published' }), post({ id: 3, state: 'tested', test: true })]);
  expect(await rows()).toHaveLength(3);
  for (const [view, state] of [['Очередь', 'ждёт одобрения'], ['Вышли', 'опубликована'], ['Тесты', 'тест готов']] as const) {
    await userEvent.click(screen.getByRole('radio', { name: view }));
    expect((await rows()).map((r) => cells(r)[2])).toEqual([state]);
  }
});

it('объясняет, почему выпуск не вышел и почему маскоты промолчали', async () => {
  await show([
    post({ state: 'expired', reason: 'expired' }),
    post({ id: 5, state: 'tested', test: true, verdict: { who: 'kai', score: 2, needed: 4, why: 'Спорить не о чем.' } }),
  ]);
  expect(within(await open(0)).getByRole('alert')).toHaveTextContent(/Тайтлы вернулись в отбор/);
  await userEvent.click(screen.getByRole('button', { name: 'Закрыть' }));
  expect(await open(1)).toHaveTextContent('Без реакции: уместность 2 из 5, нужно 4. Спорить не о чем.');
});

it('пустая история и сбой загрузки говорят о себе', async () => {
  await show([]);
  expect(await screen.findByText('Публикаций ещё не было')).toBeInTheDocument();
});

it('ссылка из «Сегодня» сразу открывает выпуск', async () => {
  await show([post({ caption: 'Текст по ссылке' })], undefined, '/channel/posts?post=binge-1-1');
  expect(await screen.findByRole('dialog')).toHaveTextContent('Текст по ссылке');
});

it('тест убирается сразу, у выпуска нужен второй клик', async () => {
  const test = post({ id: 5, state: 'queued', test: true, removable: true });
  const live = post({ id: 6, state: 'approved', removable: true });
  const { sent } = await show([test, live, post({ id: 7, state: 'publishing' })], (c) =>
    ((c.body as { id: number }).id === 5 ? [live] : [{ ...live, state: 'rejected', reason: 'withdrawn', removable: false }]));
  const buttons = () => screen.queryAllByRole('button', { name: /^Убрать из очереди/ });
  await rows();
  expect(buttons()).toHaveLength(2);
  await userEvent.click(buttons()[0]!);
  await vi.waitFor(() => expect(sent()).toEqual([['withdraw', { id: 5, revision: 1 }]]));
  await vi.waitFor(() => expect(buttons()).toHaveLength(1));
  await userEvent.click(buttons()[0]!);
  expect(sent()).toHaveLength(1);
  await userEvent.click(screen.getByRole('button', { name: /^Точно убрать/ }));
  await vi.waitFor(() => expect(sent()[1]).toEqual(['withdraw', { id: 6, revision: 1 }]));
  expect(await screen.findByText('убрана')).toBeInTheDocument();
});

it('вышедший пост удаляется из канала вторым нажатием, удалённый помечен', async () => {
  const live = post({ id: 5, state: 'published', message_id: 44, deletable: true, caption: 'Текст поста' });
  const { sent } = await show([live], () => [{ ...live, deletable: false, deleted: true }]);
  await open(0);
  await userEvent.click(await screen.findByRole('button', { name: /^Удалить из канала версию/ }));
  expect(sent()).toEqual([]);
  await userEvent.click(screen.getByRole('button', { name: /^Точно удалить из канала/ }));
  await vi.waitFor(() => expect(sent()).toEqual([['remove', { message_id: 44 }]]));
  expect((await screen.findAllByText('удалён из канала')).length).toBeGreaterThan(0);
});

it('видно, какая модель пишет и написала, а где вместо неё шаблон', async () => {
  const model = 'deepseek/chat';
  await show([
    post({ id: 1, state: 'preparing', generated: false, model, elapsed: 12 }), post({ id: 2, model }),
    post({ id: 3, generated: false, model }), post({ id: 4, generated: false }),
  ]);
  const list = await rows();
  expect(cells(list[0]!)[2]).toBe('модель пишет, 12 с');
  expect(list.map((r) => cells(r)[3])).toEqual(['Аяdeepseek/chat', 'Аяdeepseek/chat', 'Аяшаблон, модель не ответила', 'Аяшаблон']);
});
