import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { TodayScreen } from './TodayScreen';

afterEach(() => vi.unstubAllGlobals());

const rubric = (name: string, extra: object = {}) => ({ rubric: name, mode: 'moderated', weekdays: [2], publish_minute: 1140, author: null, model: 'cheap:x', topics_target: 5, topics_auto: false, ...extra });
const outlook = (name: string, extra: object = {}) => ({ rubric: name, needs_model: false, stock: null, proposed: null, search: null, today: null, standard_weekdays: [2], standard_minute: 1140, ...extra });
const schedule = (rubrics: object[], outlooks: object[], plan: object = {}) => ({
  today: '2026-12-22', day_load: 3, week_load: 18, published: [], models: [], authors: [],
  plan: { digest: { mode: 'moderated', publish_minute: 540 }, paused_until: null, reactions: 'apt', rubrics, ...plan }, outlook: outlooks,
});
const post = (extra: object = {}) => ({
  rubric: 'news', id: 1, revision: 1, state: 'waiting', author: 'Ая', caption: 'Текст', day: '2026-12-22', test: false, created_at: '2026-12-22T10:00:00Z', generated: true,
  message_id: null, reason: null, model: null, elapsed: null, removable: true, publishable: true, deletable: false, deleted: false, removal: null, ...extra,
});
const overview = (open_quarantine: number) => ({
  users: { total: 5, new_7d: 1, active_7d: 3, pro: 2, blocked: 1 },
  money: { stars_1d: 0, stars_7d: 10, stars_30d: 20, stars_total: 30, payments_30d: 2, refunded_30d: 0, anomalies: 0 },
  titles: 100, open_quarantine, outbox_pending: 0, signups_14d: [], payments_14d: [],
});
const provider = (breaker: string) => ({ provider: 'kitsu', enabled: true, default_enabled: true, unavailable: null, blocked_by_policy: false, policy: {}, health: { breaker, ok_count: 1, error_count: 1, opened_count: 0, last_error: null, last_error_at: null, calls_by_day: [] } });

function api({ anime = schedule([], []), manga = schedule([], [], { digest: null }), posts = [] as object[], quarantine = 0, breaker = 'closed', fail = '' } = {}) {
  let history = posts;
  return stubApi((c) => {
    if (fail && c.path === fail) return { status: 500, body: {} };
    if (c.path === '/v1/admin/editorial/publish') { history = [post({ state: 'approved', publishable: false })]; return { body: { rubric: 'news', settings: { mode: 'moderated' }, posts: history } }; }
    if (c.path === '/v1/admin/editorial/topics') return { body: { items: [], search: null } };
    if (c.path === '/v1/admin/editorial/history') return { body: history };
    if (c.path === '/v1/admin/editorial/schedule') return { body: c.query.includes('manga') ? manga : anime };
    if (c.path === '/v1/admin/overview') return { body: overview(quarantine) };
    if (c.path === '/v1/admin/catalog/providers') return { body: { providers: [provider(breaker)] } };
    return undefined;
  });
}
const panel = (name: string) => within(screen.getByRole('heading', { name }).closest('section')!);
const tasks = async () => within(await screen.findByRole('list', { name: 'Нужно решение' }));

it('собирает всё, что стоит без владельца, и ведёт туда, где это решают', async () => {
  api({
    anime: schedule([rubric('news'), rubric('thoughts', { weekdays: [3] }), rubric('details', { model: null }), rubric('hidden')], [outlook('news'), outlook('thoughts', { stock: 1, proposed: 3 }), outlook('details', { needs_model: true }), outlook('hidden')]),
    posts: [post(), post({ id: 2, test: true }), post({ id: 3, state: 'published', publishable: false })], quarantine: 6, breaker: 'open',
  });
  await renderApp(<TodayScreen />);
  const list = await tasks();
  expect(list.getAllByRole('listitem').map((li) => li.querySelector('b')?.textContent)).toEqual(['Новости', 'Мысли вслух', 'Особенности тайтлов', 'kitsu', 'Карантин']);
  expect(list.getByRole('link', { name: 'Прочитать' })).toHaveAttribute('href', '/channel/posts?post=news-1-1');
  expect(list.getByRole('link', { name: 'Выбрать' })).toHaveAttribute('href', '/channel/rubrics?r=thoughts&tab=topics');
  expect(list.getByText('3 темы ждут выбора')).toBeInTheDocument();
  expect(list.getByText('6 спорных записей источников')).toBeInTheDocument();
});

it('выпуск публикуется прямо отсюда вторым нажатием и уходит из списка', async () => {
  const calls = api({ posts: [post()] });
  await renderApp(<TodayScreen />);
  const list = await tasks();
  await userEvent.click(list.getByRole('button', { name: /^Опубликовать/ }));
  expect(calls.some((c) => c.method === 'POST')).toBe(false);
  await userEvent.click(list.getByRole('button', { name: /^Точно опубликовать/ }));
  expect(await screen.findByText('Всё разобрано')).toBeInTheDocument();
  expect(calls.find((c) => c.method === 'POST')?.body).toEqual({ id: 1, revision: 1 });
});

it('пустой запас тем: поиск запускается с этого же экрана, идущий поиск делом не считается', async () => {
  const empty = (search: string | null) => schedule([rubric('thoughts')], [outlook('thoughts', { stock: 0, proposed: 0, search })]);
  const calls = api({ anime: empty(null) });
  const view = await renderApp(<TodayScreen />);
  await userEvent.click((await tasks()).getByRole('button', { name: 'Найти темы' }));
  await vi.waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.query.includes('rubric=thoughts'))).toBe(true));
  view.unmount();
  api({ anime: empty('running') });
  await renderApp(<TodayScreen />);
  expect(await screen.findByText('Всё разобрано')).toBeInTheDocument();
});

it('без части данных не говорит «всё разобрано»', async () => {
  api({ fail: '/v1/admin/overview' });
  await renderApp(<TodayScreen />);
  expect(await screen.findByText('Часть данных не загрузилась, список может быть неполным.')).toBeInTheDocument();
  expect(screen.queryByText('Всё разобрано')).toBeNull();
});

it('план каналов на сегодня: время и состояние выпусков, на паузе вместо него предупреждение', async () => {
  api({
    anime: schedule([rubric('news', { publish_minute: 840 }), rubric('hidden', { mode: 'manual' })], [outlook('news'), outlook('hidden')]),
    manga: schedule([rubric('manga_news')], [outlook('manga_news')], { digest: null, paused_until: '2026-12-31' }),
    posts: [post({ state: 'published', publishable: false })],
  });
  await renderApp(<TodayScreen />);
  const anime = panel('Канал аниме сегодня');
  await vi.waitFor(() => expect(anime.getAllByRole('listitem').map((li) => li.textContent)).toEqual(['09:00Утренний дайджестпо плану', '14:00Новостиопубликована']));
  expect(panel('Канал манги сегодня').getByText(/Канал на паузе до 31 дек/)).toBeInTheDocument();
});
