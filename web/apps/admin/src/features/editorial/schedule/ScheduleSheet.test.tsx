import { fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../../test-utils';
import type { ChannelSchedule, RubricPlan } from './plan';
import { ScheduleSheet } from './ScheduleSheet';
import { TodayLine } from './TodayLine';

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

async function show(schedule = base) {
  const onOpenChange = vi.fn();
  const onOpenRubric = vi.fn();
  const calls = stubApi((c) => ({ body: c.method === 'PUT' ? { ...schedule, plan: c.body } : schedule }));
  await renderApp(<><TodayLine channel="anime" /><ScheduleSheet channel="anime" open onOpenChange={onOpenChange} onOpenRubric={onOpenRubric} /></>);
  await screen.findByRole('tablist');
  return { onOpenChange, onOpenRubric, saved: () => calls.filter((c) => c.method === 'PUT').map((c) => c.body as ChannelSchedule['plan']) };
}
const pick = async (list: string, option: string, within_ = screen as Pick<typeof screen, 'getByRole'>) => {
  await userEvent.click(within_.getByRole('combobox', { name: list }));
  await userEvent.click(await screen.findByRole('option', { name: option }));
};

it('открывается на сегодняшнем дне: рубрики, их состояние и предупреждения', async () => {
  await show();
  expect(screen.getByRole('tab', { selected: true })).toHaveTextContent(/вт 3 поста/i);
  const details = within(screen.getByRole('article', { name: 'Особенности тайтлов' }));
  expect(details.getByText('сегодня: ждёт одобрения')).toBeInTheDocument();
  expect(details.getByText(/Не выбрана модель/)).toBeInTheDocument();
  expect(within(screen.getByRole('article', { name: 'Новости' })).getByText(/Настройки общие для всех дней рубрики: вт, пт/)).toBeInTheDocument();
  expect(screen.getByText('11 из 18 постов в неделю')).toBeInTheDocument();
  expect(screen.getByText('на этой неделе уже вышло: 3')).toBeInTheDocument();
});

it('замена меняет рубрику дня и загрузку, сохраняется вся неделя разом', async () => {
  const { saved } = await show();
  expect(screen.getByRole('button', { name: 'Сохранить расписание' })).toBeDisabled();
  await pick('Заменить на…', 'За пределами популярного', within(screen.getByRole('article', { name: 'Новости' })));
  expect(screen.queryByRole('article', { name: 'Новости' })).toBeNull();
  const hidden = within(screen.getByRole('article', { name: 'За пределами популярного' }));
  fireEvent.change(hidden.getByLabelText('Время по Москве'), { target: { value: '03:00' } });
  expect(hidden.getByText('От 09:00 до 23:00')).toBeInTheDocument();
  fireEvent.change(hidden.getByLabelText('Время по Москве'), { target: { value: '15:30' } });
  expect(hidden.queryByText('От 09:00 до 23:00')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Сохранить расписание' }));
  await vi.waitFor(() => expect(saved()).toHaveLength(1));
  expect(saved()[0]!.rubrics.map((r) => [r.rubric, r.weekdays, r.publish_minute])).toEqual([['news', [5], 840], ['details', [2], 1140], ['hidden', [2, 3], 930]]);
  await vi.waitFor(() => expect(screen.getByRole('button', { name: 'Сохранить расписание' })).toBeDisabled());
});

it('перегруженный день виден на вкладке и в загрузке', async () => {
  await show();
  await pick('Добавить рубрику…', 'За пределами популярного');
  expect(screen.getByRole('tab', { selected: true })).toHaveTextContent(/вт 4 поста/i);
  expect(screen.getByRole('status', { name: '' })).toHaveTextContent('За неделю норма, но 1 день перегружен: больше 3 постов.');
});

it('несохранённую неделю не теряет молча', async () => {
  const { onOpenChange, onOpenRubric } = await show();
  await userEvent.click(within(screen.getByRole('article', { name: 'Новости' })).getByRole('button', { name: 'Убрать из дня' }));
  await userEvent.click(screen.getByRole('button', { name: 'Закрыть расписание' }));
  expect(onOpenChange).not.toHaveBeenCalled();
  expect(screen.getByRole('alert')).toHaveTextContent('Есть несохранённые правки.');
  await userEvent.click(screen.getByRole('button', { name: 'Уйти без сохранения' }));
  expect(onOpenChange).toHaveBeenCalledWith(false);
  // правки сброшены, переход к рубрике уже не спрашивает
  await userEvent.click(within(screen.getByRole('article', { name: 'Новости' })).getByRole('button', { name: 'Все настройки' }));
  expect(onOpenRubric).toHaveBeenCalledWith('news');
});

it('сегодняшний план одной строкой, на паузе вместо него предупреждение', async () => {
  stubApi(() => ({ body: base }));
  const view = await renderApp(<TodayLine channel="anime" />);
  expect(await screen.findByText('Сегодня: 09:00 Утренний дайджест · 14:00 Новости · 19:00 Особенности тайтлов (ждёт одобрения)')).toBeInTheDocument();
  view.unmount();
  stubApi(() => ({ body: { ...base, plan: { ...base.plan, paused_until: '2026-12-31' } } }));
  await renderApp(<TodayLine channel="anime" />);
  expect(await screen.findByText(/Канал на паузе до 31 дек/)).toBeInTheDocument();
});

it('запас тем: сколько держать, кто одобряет и чего не хватает', async () => {
  const thoughts = (extra: object) => ({ ...base, plan: { ...base.plan, rubrics: [rubric('thoughts', [2])] }, outlook: [outlook('thoughts', { needs_model: true, stock: 0, proposed: 2, ...extra })] });
  const { saved } = await show(thoughts({}));
  const slot = within(screen.getByRole('article', { name: 'Мысли вслух' }));
  expect(slot.getByText(/2 ждут вашего решения/)).toBeInTheDocument();
  await pick('Держать в запасе', '7 тем', slot);
  await pick('Кто выбирает темы', 'Берутся сами', slot);
  expect(slot.queryByText(/ждут вашего решения/)).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Сохранить расписание' }));
  await vi.waitFor(() => expect(saved()[0]!.rubrics[0]).toMatchObject({ topics_target: 7, topics_auto: true }));
});

it.each([['running', /поиск уже идёт/], ['model', /последний поиск сорвался/], [null, /Поиск начнётся сам/]] as const)('пустой запас, поиск %s', async (search, text) => {
  await show({ ...base, plan: { ...base.plan, rubrics: [rubric('thoughts', [2])] }, outlook: [outlook('thoughts', { stock: 0, proposed: 0, search })] });
  expect(screen.getByText(text)).toBeInTheDocument();
});

it('у канала манги своя неделя: без дайджеста, запросы с каналом', async () => {
  const manga: ChannelSchedule = { ...base, plan: { ...base.plan, digest: null, rubrics: [rubric('manga_chapters', [1, 2, 3, 4, 5, 6, 7], { publish_minute: 600 })] }, outlook: [outlook('manga_chapters')] };
  const calls = stubApi((c) => ({ body: c.method === 'PUT' ? { ...manga, plan: c.body } : manga }));
  await renderApp(<><TodayLine channel="manga" /><ScheduleSheet channel="manga" open onOpenChange={() => {}} onOpenRubric={() => {}} /></>);
  expect(await screen.findByRole('dialog', { name: 'Расписание канала манги' })).toBeInTheDocument();
  expect(await screen.findByRole('article', { name: 'Новые главы' })).toBeInTheDocument();
  expect(screen.queryByRole('article', { name: 'Утренний дайджест' })).toBeNull();
  expect(screen.getByText('Сегодня: 10:00 Новые главы')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Убрать из дня' }));
  await userEvent.click(screen.getByRole('button', { name: 'Сохранить расписание' }));
  await vi.waitFor(() => expect(calls.some((c) => c.method === 'PUT')).toBe(true));
  expect(calls.every((c) => c.query.includes('channel=manga'))).toBe(true);
});
