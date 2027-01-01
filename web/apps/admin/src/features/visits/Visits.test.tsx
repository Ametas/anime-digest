import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import type { Report, VisitRow } from './hooks';
import { VisitsScreen } from './VisitsScreen';

const totals = { people: 10, visits: 20, views: 60, actions: 5, seconds: 2400, bounces: 5, newcomers: 4 };
const REPORT: Report = {
  totals, previous: { ...totals, people: 8, visits: 0 }, online: 1,
  days: [{ day: '2026-12-23', guests: 2, users: 1, visits: 3, views: 9 }, { day: '2026-12-24', guests: 0, users: 0, visits: 0, views: 0 }],
  hours: [{ weekday: 3, hour: 21, visits: 7 }],
  sources: [{ key: 'channel', count: 15, people: 7 }, { key: 'direct', count: 5, people: 3 }],
  referrers: [], tags: [{ key: 'channel-news', count: 15, people: 7 }],
  countries: [{ key: 'KZ', count: 12, people: 6 }, { key: '?', count: 8, people: 4 }],
  devices: [{ key: 'phone', count: 20, people: 10 }], browsers: [{ key: 'other', count: 20, people: 10 }], systems: [],
  pages: [{ page: '/anime/:id', views: 30, people: 8, seconds: 95, entries: 12, exits: 9 }],
  titles: [{ id: 5, name: 'Врата Штейна', views: 11, people: 6 }],
  actions: [{ key: 'ask', count: 5, people: 2 }],
  funnel: { guests: 8, entered: 4, added: 2, returned: 1 },
  cohorts: [{ week: '2026-12-14', people: 4, returned: [1] }, { week: '2026-12-21', people: 3, returned: [] }],
};
const row = (id: number, extra: Partial<VisitRow> = {}): VisitRow => ({
  id, started_at: '2026-12-24T18:00:00Z', last_at: '2026-12-24T18:05:00Z', telegram_id: null, name: null, guest: 'a1b2', repeated: false, source: 'channel', referrer: '', tag: 'channel-news',
  country: 'KZ', device: 'phone', browser: 'Chrome', os: 'Android', entry_page: '/anime/:id', exit_page: '/', views: 2, actions: 1, seconds: 80, ...extra,
});
const DETAILS = {
  visit: row(7), total: 2, others: [row(3, { repeated: true })],
  hits: [
    { at: '2026-12-24T18:00:00Z', kind: 'view', name: '/anime/:id', title: 'Врата Штейна', seconds: 80 },
    { at: '2026-12-24T18:01:00Z', kind: 'action', name: 'ask', title: null, seconds: 0 },
  ],
};

function api(report: Report = REPORT) {
  return stubApi((c) => {
    if (c.path === '/v1/admin/visits/export') return { body: 'csv' };
    if (c.path === '/v1/admin/visits/report') return { body: report };
    if (c.path === '/v1/admin/visits/7') return { body: DETAILS };
    if (c.path === '/v1/admin/visits') return { body: c.query.includes('before=') ? { items: [row(1)], next: null } : { items: [row(7), row(6, { name: 'Аня', telegram_id: 42, guest: null, repeated: true })], next: 6 } };
    return undefined;
  });
}

afterEach(() => vi.unstubAllGlobals());

describe('аналитика', () => {
  it('числа сравниваются с прошлым периодом, коды переведены', async () => {
    api();
    await renderApp(<VisitsScreen />);
    expect(await screen.findByText('+25 % к прошлому периоду', { normalizer: (s) => s.replace(/\s/g, ' ') })).toBeInTheDocument();
    expect(screen.getAllByText('сравнить не с чем')).toHaveLength(2);
    expect(within(screen.getByRole('list', { name: 'Откуда приходят' })).getByText('Канал')).toBeInTheDocument();
    expect(within(screen.getByRole('list', { name: 'Страны' })).getByText('Казахстан')).toBeInTheDocument();
    expect(within(screen.getByRole('table', { name: 'Куда заходят' })).getByText('Страница аниме')).toBeInTheDocument();
    expect(within(screen.getByRole('table', { name: 'Кто возвращается' })).getByText(/25\s%/)).toBeInTheDocument();
  });

  it('отборы уходят в запросы сводки и журнала', async () => {
    const calls = api();
    await renderApp(<VisitsScreen />, '/?days=7');
    await userEvent.click(await screen.findByRole('radio', { name: 'Гости' }));
    await userEvent.click(screen.getByRole('button', { name: 'Считать администраторов' }));
    await vi.waitFor(() => {
      for (const path of ['/v1/admin/visits/report', '/v1/admin/visits']) expect(calls.some((c) => c.path === path && c.query === '?days=7&who=guest&staff=true')).toBe(true);
    });
  });

  it('журнал догружается, строка открывает визит по шагам', async () => {
    api();
    await renderApp(<VisitsScreen />);
    const journal = await screen.findByRole('table', { name: 'Журнал визитов' });
    expect(within(journal).getByText('Гость a1b2')).toBeInTheDocument();
    expect(within(journal).getByText('Аня')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Показать ещё' }));
    await vi.waitFor(() => expect(within(journal).getAllByRole('row')).toHaveLength(4));
    await userEvent.click(within(journal).getAllByRole('button')[0]!);
    const steps = await screen.findByRole('table', { name: 'По шагам' });
    expect(within(steps).getByText('Страница аниме · Врата Штейна')).toBeInTheDocument();
    expect(within(steps).getByText('Спросили маскота')).toBeInTheDocument();
    expect(screen.getByRole('table', { name: 'Другие визиты' })).toBeInTheDocument();
  });

  it('один человек из адреса: журнал только о нём, кнопка возвращает всех', async () => {
    const calls = api();
    await renderApp(<VisitsScreen />, '/?u=42');
    expect(await screen.findByText('Визиты пользователя 42')).toBeInTheDocument();
    expect(calls.some((c) => c.path === '/v1/admin/visits' && c.query.includes('telegram_id=42'))).toBe(true);
    await userEvent.click(screen.getByRole('button', { name: 'Показать всех' }));
    expect(await screen.findByText('Журнал визитов')).toBeInTheDocument();
  });

  it('CSV скачивается с теми же отборами, что на экране', async () => {
    const calls = api();
    const saved: string[] = [];
    URL.createObjectURL = vi.fn(() => 'blob:visits');
    URL.revokeObjectURL = vi.fn();
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) { saved.push(this.download); });
    await renderApp(<VisitsScreen />, '/?days=7&who=guest');
    await userEvent.click(await screen.findByRole('button', { name: 'Скачать CSV' }));
    await vi.waitFor(() => expect(saved).toEqual(['neksa-visits-7d.csv']));
    expect(calls.some((c) => c.path === '/v1/admin/visits/export' && c.query === '?days=7&who=guest&staff=false')).toBe(true);
    click.mockRestore();
  });

  it('пустой сайт: объяснение вместо нулей', async () => {
    const none = { ...totals, people: 0, visits: 0 };
    api({ ...REPORT, totals: none, previous: none });
    await renderApp(<VisitsScreen />);
    expect(await screen.findByText('Посещений пока нет')).toBeInTheDocument();
    expect(screen.queryByRole('table', { name: 'Куда заходят' })).toBeNull();
  });
});
