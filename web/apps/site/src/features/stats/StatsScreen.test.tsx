import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { useState } from 'react';
import { type Period } from './hooks';
import { StatsPeriodPicker, StatsScreen } from './StatsScreen';

function Harness() {
  const [period, setPeriod] = useState<Period>('all');
  return <><StatsPeriodPicker value={period} onChange={setPeriod} /><StatsScreen period={period} /></>;
}

const stats = (period: string, total: number) => ({
  period, total, episodes: 321, minutes: 1440 + 125, minutes_is_estimate: true, avg_rating: 8.26,
  by_status: { planned: 3, watching: 4, completed: 20, on_hold: 1, dropped: 2 },
  rating_distribution: [0, 0, 0, 0, 1, 2, 5, 8, 4, 2],
  top_genres: [{ id: 1, name: 'Комедия', count: 9 }, { id: 2, name: 'Драма', count: 4 }],
  by_month: [{ month: '2026-10', episodes: 40, completed: 2 }, { month: '2026-11', episodes: 12, completed: 1 }],
});

const activity = {
  timezone: 'UTC', from: '2026-11-30', to: '2026-12-04', episodes: 7, active_days: 2, streak: { current: 2, best: 5 },
  days: ['2026-11-30', '2026-12-01', '2026-12-02', '2026-12-03', '2026-12-04', '2026-12-05', '2026-12-06'].map((date, i) => ({ date, episodes: i === 3 ? 3 : i === 4 ? 4 : 0 })),
};

function stub(calls: string[], empty = false) {
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const url = new URL((input as Request).url);
    const json = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    if (url.pathname.endsWith('/sources')) return json({ manga: true, default_source: 'shikimori', sources: [] });
    if (url.pathname.endsWith('/activity')) return json(url.searchParams.get('media') === 'manga' ? { ...activity, episodes: 386 } : activity);
    if (url.pathname.endsWith("/achievements")) return json({ items: [
      { code: "habit", rarity: "uncommon", unlocked: true, goal: 7, progress: 9, metric: "best_streak" },
      { code: "secret_2", rarity: "epic", unlocked: false, hidden: true, secret: true, metric: "hidden", goal: 0, progress: 0 },
    ], mascot: 'kai' });
    calls.push(url.searchParams.get('period') ?? '');
    const body = stats(url.searchParams.get('period') ?? 'all', url.searchParams.get('period') === 'year' ? 7 : 30);
    if (url.searchParams.get('media') === 'manga') return json({ ...body, episodes: 386, volumes: 42, minutes: 0 });
    return json(empty ? { ...body, avg_rating: null, top_genres: [] } : body);
  });
}

async function renderScreen() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><Harness /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('экран статистики', () => {
  it('главная плитка, кольцо оценки, статусы, жанры и динамика из API; время помечено как оценка', async () => {
    stub([]);
    await renderScreen();
    expect(await screen.findByText('321')).toBeInTheDocument();
    expect(screen.getByText(/1 д 2 ч 5 мин · приблизительно/)).toBeInTheDocument();
    expect(screen.getByRole('img', { name: '8,3 из 10' })).toHaveTextContent('8,3');
    expect(screen.getByText('по 22 из 30 тайтлов')).toBeInTheDocument();
    const genres = screen.getByRole('list', { name: 'Любимые жанры' });
    expect(within(genres).getByText('Комедия')).toBeInTheDocument();
    expect(screen.getByRole('img', { name: 'По статусам' })).toHaveTextContent('30');
    expect(screen.getByText('Смотрю · 4')).toBeInTheDocument();
    const months = screen.getByRole('list', { name: 'Динамика по месяцам' });
    expect(within(months).getAllByRole('listitem')).toHaveLength(2);
    expect(within(months).getByText('40')).toBeInTheDocument();
  });

  it('серия дней подряд и тепловая карта из API активности', async () => {
    stub([]);
    await renderScreen();
    const streak = (await screen.findByText('Дней подряд')).parentElement!;
    expect(streak).toHaveTextContent('2');
    expect(streak).toHaveTextContent('рекорд: 5 дней');
    expect(await screen.findByRole('img', { name: 'Активность: 7 серий, активных дней 2' })).toBeInTheDocument();
    expect(document.querySelectorAll('i[title]')).toHaveLength(7);
    expect(document.querySelector('i[title="4 дек.: 4 серии"]')).not.toBeNull();
  });

  it('смена периода запрашивает его у API', async () => {
    const calls: string[] = [];
    stub(calls);
    await renderScreen();
    await userEvent.click(await screen.findByRole('radio', { name: 'Год' }));
    await vi.waitFor(() => expect(calls).toContain('year'));
  });

  it('переключается на мангу: главы и тома вместо серий и времени, без достижений аниме', async () => {
    stub([]);
    await renderScreen();
    expect(await screen.findByText('Привычка')).toBeInTheDocument();
    await userEvent.click(await screen.findByRole('radio', { name: 'Манга' }));
    expect(await screen.findByText('Глав')).toBeInTheDocument();
    expect(await screen.findByText('386')).toBeInTheDocument();
    expect(screen.getByText('и 42 тома')).toBeInTheDocument();
    expect(screen.queryByText(/приблизительно/)).toBeNull();
    expect(screen.getByText('Читаю · 4')).toBeInTheDocument();
    expect(await screen.findByRole('img', { name: 'Активность: 386 глав, активных дней 2' })).toBeInTheDocument();
    expect(screen.queryByText('Привычка')).toBeNull();
  });

  it('нет оценок и жанров — подсказка, а не «0» и пустота', async () => {
    stub([], true);
    await renderScreen();
    expect(await screen.findByText('Оценок пока нет.')).toBeInTheDocument();
    expect(screen.getByText('Жанры появятся, когда вы начнёте смотреть.')).toBeInTheDocument();
  });
});

it('коллекция оставляет у секрета только редкость и знак вопроса, фильтры меняют список', async () => {
  stub([]);
  await renderScreen();
  expect(await screen.findByText('Привычка')).toBeInTheDocument();
  expect(screen.getByText('Эпическая')).toBeInTheDocument();
  expect(screen.getByText('?')).toBeInTheDocument();
  expect(screen.queryByText('0 из 0')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: /Вся коллекция/ }));
  await userEvent.click(screen.getByRole('radio', { name: 'Секретные' }));
  expect(screen.queryByText('Привычка')).toBeNull();
  await userEvent.click(screen.getByRole('radio', { name: 'Получены' }));
  expect(screen.queryByText('?')).toBeNull();
  expect(screen.getByText('Привычка')).toBeInTheDocument();
});

it('открывает реплику маскота с клавиатуры и не выдаёт условие секрета', async () => {
  stub([]);
  await renderScreen();
  const first = await screen.findByRole('button', { name: 'Привычка · Необычная' });
  first.focus();
  await userEvent.keyboard('{Enter}');
  const popup = await screen.findByRole('dialog', { name: 'Привычка' });
  expect(popup).toHaveTextContent('Семь дней подряд');
  await userEvent.keyboard('{Escape}');
  await vi.waitFor(() => expect(first).toHaveFocus());
  await userEvent.click(screen.getByRole('button', { name: 'Секретное достижение · Эпическая' }));
  const secret = await screen.findByRole('dialog', { name: 'Секретное достижение' });
  // реплика маскота дня из ответа API (Кай)
  expect(secret).toHaveTextContent('Кай');
  expect(secret).toHaveTextContent('Обожаю, когда не знаешь');
  expect(within(secret).queryByRole('progressbar')).toBeNull();
  expect(within(secret).getByText('?')).toBeInTheDocument();
});
