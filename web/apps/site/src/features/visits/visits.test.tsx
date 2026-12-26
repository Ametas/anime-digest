import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ReactNode } from 'react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { readArrival, takeArrival } from './arrival';
import { resetNoticeCache } from './notice';
import { PrivacyScreen } from './PrivacyScreen';
import { useVisits } from './useVisits';
import { VisitNotice } from './VisitNotice';

/** Сервер в миниатюре: помнит отказ, складывает отчёты. */
function server() {
  const state = { counted: true, reports: [] as Record<string, unknown>[], fail: false, support: null as string | null };
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    if (state.fail) return new Response('{}', { status: 500, headers: { 'content-type': 'application/problem+json' } });
    if (req.method === 'POST') state.reports.push((await req.json()) as Record<string, unknown>);
    if (req.method === 'PUT') state.counted = ((await req.json()) as { counted: boolean }).counted;
    if (req.method === 'GET') return new Response(JSON.stringify({ counted: state.counted, keep_days: 90, support_url: state.support }), { headers: { 'content-type': 'application/json' } });
    return new Response(null, { status: 204 });
  });
  return state;
}

async function show(ui: ReactNode) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <MemoryRouter>{ui}</MemoryRouter>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

function Page({ path }: { path: string }) {
  useVisits(path);
  return null;
}

beforeEach(() => { localStorage.clear(); resetNoticeCache(); window.history.replaceState(null, '', '/'); });
afterEach(() => { takeArrival(); vi.unstubAllGlobals(); });

describe('учёт посещений', () => {
  it('на странице приватности есть куда написать, если поддержка настроена', async () => {
    const api = server();
    const view = await show(<PrivacyScreen />);
    await screen.findByText('Cookie');
    expect(screen.queryByRole('link', { name: 'Написать' })).toBeNull();
    view.unmount();
    api.support = 'https://t.me/anime_hub_bot?start=support';
    await show(<PrivacyScreen />);
    expect((await screen.findByRole('link', { name: 'Написать' })).getAttribute('href')).toBe(api.support);
  });

  it('источник уходит с первым отчётом, а метка пропадает из адреса', async () => {
    const api = server();
    window.history.replaceState(null, '', '/anime/5?from=channel-news&utm_medium=x&tab=1');
    readArrival();
    expect(window.location.search).toBe('?tab=1');
    const view = await show(<Page path="/anime/5" />);
    view.rerender(<MemoryRouter><Page path="/" /></MemoryRouter>);
    await vi.waitFor(() => expect(api.reports.length).toBeGreaterThan(0));
    expect(api.reports[0]).toEqual({ from: 'channel-news', events: [{ kind: 'view', path: '/anime/5' }] });
    expect(api.reports.slice(1).every((r) => !('from' in r))).toBe(true);
  });

  it('после отказа страница ничего не шлёт', async () => {
    const api = server();
    localStorage.setItem('visits-notice', 'off');
    await show(<Page path="/" />);
    await act(async () => { await Promise.resolve(); });
    expect(api.reports).toEqual([]);
  });
});

describe('уведомление', () => {
  it('«Понятно» убирает его и запоминается', async () => {
    server();
    const { unmount } = await show(<VisitNotice />);
    await userEvent.click(screen.getByRole('button', { name: 'Понятно' }));
    expect(screen.queryByRole('region')).toBeNull();
    unmount();
    resetNoticeCache();
    await show(<VisitNotice />);
    expect(screen.queryByRole('region')).toBeNull();
  });

  it('отказ сохраняется на сервере; сбой виден, уведомление остаётся', async () => {
    const api = server();
    api.fail = true;
    await show(<VisitNotice />);
    const refuse = screen.getByRole('button', { name: 'Не считать меня' });
    await userEvent.click(refuse);
    expect(await screen.findByRole('alert')).toHaveTextContent('Не получилось сохранить');
    api.fail = false;
    await userEvent.click(refuse);
    await vi.waitFor(() => expect(screen.queryByRole('region')).toBeNull());
    expect(api.counted).toBe(false);
  });
});

describe('страница о конфиденциальности', () => {
  it('срок хранения приходит из API, переключатель отключает и включает учёт', async () => {
    const api = server();
    await show(<PrivacyScreen />);
    expect(await screen.findByText(/хранятся 90 дней/)).toBeInTheDocument();
    const toggle = screen.getByRole('switch', { name: 'Считать мои посещения' });
    expect(toggle).toBeChecked();
    await userEvent.click(toggle);
    await vi.waitFor(() => expect(api.counted).toBe(false));
    await vi.waitFor(() => expect(toggle).toBeEnabled());
    expect(toggle).not.toBeChecked();
    await userEvent.click(toggle);
    await vi.waitFor(() => expect(api.counted).toBe(true));
  });
});
