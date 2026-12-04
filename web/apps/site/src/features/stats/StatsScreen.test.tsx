import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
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
    if (url.pathname.endsWith('/activity')) return json(activity);
    calls.push(url.searchParams.get('period') ?? '');
    const body = stats(url.searchParams.get('period') ?? 'all', url.searchParams.get('period') === 'year' ? 7 : 30);
    return json(empty ? { ...body, avg_rating: null, top_genres: [] } : body);
  });
}

async function renderScreen() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><Harness /></UiProvider>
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

  it('нет оценок и жанров — подсказка, а не «0» и пустота', async () => {
    stub([], true);
    await renderScreen();
    expect(await screen.findByText('Оценок пока нет.')).toBeInTheDocument();
    expect(screen.getByText('Жанры появятся, когда вы начнёте смотреть.')).toBeInTheDocument();
  });
});
