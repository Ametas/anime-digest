import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import admin from '../../locales/ru/admin.json';
import { ME, stubApi } from '../test-utils';
import { routes } from './routes';

async function open(path: string) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, admin } });
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><RouterProvider router={router} /></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return router;
}

const OVERVIEW = {
  users: { total: 5, new_7d: 1, active_7d: 3, pro: 2, blocked: 1 },
  money: { stars_1d: 0, stars_7d: 10, stars_30d: 20, stars_total: 30, payments_30d: 2, refunded_30d: 0, anomalies: 0 },
  titles: 100, open_quarantine: 0, outbox_pending: 0, signups_14d: [], payments_14d: [],
};

afterEach(() => vi.unstubAllGlobals());

describe('каркас админки', () => {
  it('с сессией показывает шапку, разделы и обзор', async () => {
    stubApi((c) => (c.path === '/v1/admin/me' ? ME : c.path === '/v1/admin/overview' ? { body: OVERVIEW } : undefined));
    await open('/');
    expect(await screen.findByRole('heading', { level: 1, name: 'Админка' })).toBeInTheDocument();
    expect(screen.getByText('Вы вошли как admin:tg42')).toBeInTheDocument();
    expect(await screen.findByText('Деньги')).toBeInTheDocument();
    expect(screen.getByRole('radiogroup', { name: 'Раздел админки' })).toBeInTheDocument();
  });

  it('без сессии (404 на проверке) предлагает войти заново и ничего не показывает', async () => {
    stubApi(() => undefined);
    await open('/users');
    expect(await screen.findByText('Сессия закончилась')).toBeInTheDocument();
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    await userEvent.click(screen.getByRole('button', { name: 'К настройкам сайта' }));
    expect(assign).toHaveBeenCalledWith('/settings');
    expect(screen.queryByRole('search')).not.toBeInTheDocument();
  });

  it('переключатель ведёт в раздел и грузит его лениво', async () => {
    stubApi((c) => (c.path === '/v1/admin/me' ? ME : c.path === '/v1/admin/site/appearance' ? { body: { holiday: 'auto', season: 'auto', fx: true, updated_at: '2026-12-01T00:00:00Z' } } : undefined));
    const router = await open('/');
    await userEvent.click(await screen.findByRole('radio', { name: 'Оформление' }));
    await vi.waitFor(() => expect(router.state.location.pathname).toBe('/look'));
    expect(await screen.findByRole('heading', { name: 'Оформление сайта' })).toBeInTheDocument();
  });

  it('выход отзывает сессию на сервере', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/me' ? ME : c.path === '/v1/auth/admin/logout' ? { status: 204 } : undefined));
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    await open('/');
    await userEvent.click(await screen.findByRole('button', { name: 'Выйти' }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/settings'));
    expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/auth/admin/logout')).toBe(true);
    expect(calls.find((c) => c.path === '/v1/auth/admin/logout')?.headers.get('x-requested-with')).toBe('anime-hub');
  });
});
