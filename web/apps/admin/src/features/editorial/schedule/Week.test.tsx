import { fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Link } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../../test-utils';
import type { ChannelSchedule, RubricPlan } from './plan';
import { WeekScreen } from './WeekScreen';

afterEach(() => vi.unstubAllGlobals());

const rubric = (name: RubricPlan['rubric'], weekdays: number[], extra: Partial<RubricPlan> = {}): RubricPlan =>
  ({ rubric: name, mode: 'moderated', weekdays, publish_minute: 1140, author: null, model: 'cheap:x', topics_target: 5, topics_auto: false, ...extra });
const outlook = (name: RubricPlan['rubric'], extra: object = {}) => ({ rubric: name, needs_model: false, stock: null, proposed: null, search: null, today: null, standard_weekdays: [3], standard_minute: 1140, ...extra });
// вторник, 22 декабря
const base: ChannelSchedule = {
  today: '2026-12-22', day_load: 3, week_load: 18, published: [1, 2, 0, 0, 0, 0, 0], models: ['cheap:x'], authors: ['Ая'],
  plan: { digest: { mode: 'moderated', publish_minute: 540 }, paused_until: null, reactions: 'apt', rubrics: [rubric('news', [2, 5], { publish_minute: 840 }), rubric('details', [2], { model: null }), rubric('hidden', [3])] },
  outlook: [outlook('news'), outlook('details', { needs_model: true, stock: 0, proposed: 0, today: 'waiting' }), outlook('hidden')],
};

const history = [{ rubric: 'details', id: 1, revision: 1, state: 'waiting', day: '2026-12-22', test: false, deleted: false }];

async function show(schedule = base, route = '/channel') {
  const calls = stubApi((c) => (c.path === '/v1/admin/editorial/history' ? { body: history } : { body: c.method === 'PUT' ? { ...schedule, plan: c.body } : schedule }));
  await renderApp(<><WeekScreen /><Link to="/away">Уйти</Link></>, route);
  await screen.findByRole('group', { name: 'Дни недели' });
  return { calls, saved: () => calls.filter((c) => c.method === 'PUT').map((c) => c.body as ChannelSchedule['plan']) };
}
const day = (name: string) => within(screen.getByRole('region', { name }));
/** Открывает карточку места: рубрику дня или, без неё, сам день. */
const place = async (weekday: string, rubricName?: string) => {
  await userEvent.click(day(weekday).getByRole('button', { name: rubricName ?? /^Добавить рубрику/ }));
  return within(rubricName ? await screen.findByRole('article', { name: rubricName }) : await screen.findByRole('group', { name: weekday }));
};
const saveButton = () => screen.queryByRole('button', { name: 'Сохранить расписание' });
const pick = async (list: string, option: string, within_: Pick<typeof screen, 'getByRole'>) => {
  await userEvent.click(within_.getByRole('combobox', { name: list }));
  await userEvent.click(await screen.findByRole('option', { name: option }));
};

it('вся неделя на экране: что выходит по дням, что с выпуском сейчас и хватает ли нормы', async () => {
  await show();
  expect(screen.getAllByRole('region').filter((r) => within(r).queryByRole('heading', { level: 3 }))).toHaveLength(7);
  const tuesday = day('Вторник');
  expect(tuesday.getByRole('heading')).toHaveTextContent('вт 22.12');
  expect(tuesday.getByText('3 поста')).toBeInTheDocument();
  expect(tuesday.getAllByRole('button', { pressed: false }).map((b) => b.textContent).filter(Boolean)).toEqual(['Утренний дайджест', 'Новости', 'Особенности тайтлов']);
  expect(await tuesday.findByText('ждёт одобрения')).toBeInTheDocument();
  expect(screen.getByText('11 из 18 постов в неделю')).toBeInTheDocument();
  expect(screen.getByText('на этой неделе уже вышло: 3')).toBeInTheDocument();
});

it('карточка места открывается по нажатию и предупреждает, чего не хватает', async () => {
  await show();
  const details = await place('Вторник', 'Особенности тайтлов');
  expect(details.getByText('сегодня: ждёт одобрения')).toBeInTheDocument();
  expect(details.getByText(/Не выбрана модель/)).toBeInTheDocument();
  const news = await place('Пятница', 'Новости');
  expect(news.getByText(/Настройки общие для всех дней рубрики: вт, пт/)).toBeInTheDocument();
  // второе нажатие закрывает
  await userEvent.click(day('Пятница').getByRole('button', { name: 'Новости' }));
  expect(screen.queryByRole('article')).toBeNull();
});

it('замена меняет рубрику дня и загрузку, сохраняется вся неделя разом', async () => {
  const { saved } = await show();
  expect(saveButton()).toBeNull();
  await pick('Заменить на…', 'За пределами популярного', await place('Вторник', 'Новости'));
  expect(day('Вторник').queryByRole('button', { name: 'Новости' })).toBeNull();
  const hidden = within(await screen.findByRole('article', { name: 'За пределами популярного' }));
  fireEvent.change(hidden.getByLabelText('Время по Москве'), { target: { value: '03:00' } });
  expect(hidden.getByText('От 09:00 до 23:00')).toBeInTheDocument();
  fireEvent.change(hidden.getByLabelText('Время по Москве'), { target: { value: '15:30' } });
  expect(hidden.queryByText('От 09:00 до 23:00')).toBeNull();
  await userEvent.click(saveButton()!);
  await vi.waitFor(() => expect(saved()).toHaveLength(1));
  expect(saved()[0]!.rubrics.map((r) => [r.rubric, r.weekdays, r.publish_minute])).toEqual([['news', [5], 840], ['details', [2], 1140], ['hidden', [2, 3], 930]]);
  await vi.waitFor(() => expect(saveButton()).toBeNull());
});

it('перенос: рубрика и открытая карточка переезжают на новый день', async () => {
  await show();
  await pick('Перенести на…', 'вс', await place('Пятница', 'Новости'));
  expect(day('Пятница').queryByRole('button', { name: 'Новости' })).toBeNull();
  expect(day('Воскресенье').getByRole('button', { name: 'Новости' })).toHaveAttribute('aria-pressed', 'true');
  expect(screen.getByRole('article', { name: 'Новости' })).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Отменить правки' }));
  expect(day('Пятница').getByRole('button', { name: 'Новости' })).toBeInTheDocument();
  expect(saveButton()).toBeNull();
});

it('перегруженный день виден в его колонке и в загрузке', async () => {
  await show();
  await userEvent.click((await place('Вторник')).getByRole('button', { name: 'Поставить: За пределами популярного' }));
  expect(day('Вторник').getByText('4 поста')).toBeInTheDocument();
  expect(screen.getByText('За неделю норма, но 1 день перегружен: больше 3 постов.')).toBeInTheDocument();
});

it('несохранённую неделю не теряет молча', async () => {
  await show();
  await userEvent.click((await place('Вторник', 'Новости')).getByRole('button', { name: 'Убрать из дня' }));
  await userEvent.click(screen.getByRole('link', { name: 'Уйти' }));
  expect(await screen.findByRole('alert')).toHaveTextContent('Есть несохранённые правки.');
  await userEvent.click(screen.getByRole('button', { name: 'Уйти без сохранения' }));
  // правки сброшены, второй раз не спрашивает
  await vi.waitFor(() => expect(saveButton()).toBeNull());
  expect(screen.queryByRole('alert')).toBeNull();
  expect(day('Вторник').getByRole('button', { name: 'Новости' })).toBeInTheDocument();
});

it('на паузе об этом сказано над неделей', async () => {
  await show({ ...base, plan: { ...base.plan, paused_until: '2026-12-31' } });
  expect(screen.getByText(/Канал на паузе до 31 дек/)).toBeInTheDocument();
});

it('запас тем: сколько держать, кто одобряет и чего не хватает', async () => {
  const thoughts = { ...base, plan: { ...base.plan, rubrics: [rubric('thoughts', [2])] }, outlook: [outlook('thoughts', { needs_model: true, stock: 0, proposed: 2 })] };
  const { saved } = await show(thoughts);
  const slot = await place('Вторник', 'Мысли вслух');
  expect(slot.getByText(/2 ждут вашего решения/)).toBeInTheDocument();
  await pick('Держать в запасе', '7 тем', slot);
  await pick('Кто выбирает темы', 'Берутся сами', slot);
  expect(slot.queryByText(/ждут вашего решения/)).toBeNull();
  await userEvent.click(saveButton()!);
  await vi.waitFor(() => expect(saved()[0]!.rubrics[0]).toMatchObject({ topics_target: 7, topics_auto: true }));
});

it.each([['running', /поиск уже идёт/], ['model', /последний поиск сорвался/], [null, /Поиск начнётся сам/]] as const)('пустой запас, поиск %s', async (search, text) => {
  await show({ ...base, plan: { ...base.plan, rubrics: [rubric('thoughts', [2])] }, outlook: [outlook('thoughts', { stock: 0, proposed: 0, search })] });
  expect((await place('Вторник', 'Мысли вслух')).getByText(text)).toBeInTheDocument();
});

it('у канала манги своя неделя: без дайджеста, запросы с каналом', async () => {
  const manga: ChannelSchedule = { ...base, plan: { ...base.plan, digest: null, rubrics: [rubric('manga_chapters', [1, 2, 3, 4, 5, 6, 7], { publish_minute: 600 })] }, outlook: [outlook('manga_chapters')] };
  const { calls, saved } = await show(manga, '/channel?ch=manga');
  expect(screen.queryByRole('button', { name: 'Утренний дайджест' })).toBeNull();
  await userEvent.click((await place('Вторник', 'Новые главы')).getByRole('button', { name: 'Убрать из дня' }));
  await userEvent.click(saveButton()!);
  await vi.waitFor(() => expect(saved()).toHaveLength(1));
  expect(calls.filter((c) => c.path === '/v1/admin/editorial/schedule').every((c) => c.query.includes('channel=manga'))).toBe(true);
});
