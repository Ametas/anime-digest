import { screen, within } from '@testing-library/react';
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
  titles: 100, open_quarantine: 6, outbox_pending: 0, signups_14d: [], payments_14d: [],
};

afterEach(() => vi.unstubAllGlobals());

describe('каркас админки', () => {
  it('с сессией показывает меню разделов и «Сегодня»', async () => {
    stubApi((c) => (c.path === '/v1/admin/me' ? ME : c.path === '/v1/admin/overview' ? { body: OVERVIEW } : undefined));
    await open('/');
    expect(await screen.findByRole('heading', { level: 1, name: 'Сегодня' })).toBeInTheDocument();
    const menu = within(screen.getByRole('navigation', { name: 'Разделы админки' }));
    // число у раздела приходит вместе с данными
    await vi.waitFor(() => expect(menu.getAllByRole('link').map((l) => l.textContent)).toEqual(['Сегодня', 'Канал', 'Люди', 'Каталог6', 'Модели', 'Настройки']));
    expect(menu.getByRole('link', { current: 'page' })).toHaveTextContent('Сегодня');
    // часть запросов не ответила: список дел честно неполон
    expect(await screen.findByText(/список может быть неполным/)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Разобрать' })).toHaveAttribute('href', '/catalog/quarantine');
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

  it('меню раскрывает раздел и ведёт на его экраны', async () => {
    stubApi((c) => (c.path === '/v1/admin/me' ? ME : c.path === '/v1/admin/site/appearance' ? { body: { holiday: 'auto', season: 'auto', fx: true, updated_at: '2026-12-01T00:00:00Z' } } : undefined));
    const router = await open('/');
    await userEvent.click(await screen.findByRole('link', { name: 'Настройки' }));
    await userEvent.click(await screen.findByRole('link', { name: 'Оформление' }));
    await vi.waitFor(() => expect(router.state.location.pathname).toBe('/look'));
    expect(await screen.findByRole('heading', { name: 'Праздники и сезоны' })).toBeInTheDocument();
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

  it('поиск по Ctrl K: экран, рубрика и человек; Enter открывает первое', async () => {
    stubApi((c) => (c.path === '/v1/admin/me' ? ME : undefined));
    const router = await open('/system');
    await screen.findByRole('navigation', { name: 'Разделы админки' });
    await userEvent.keyboard('{Control>}k{/Control}');
    const field = await screen.findByRole('searchbox', { name: 'Поиск по админке' });
    await vi.waitFor(() => expect(field).toHaveFocus());
    await userEvent.type(field, 'снег');
    const found = () => within(screen.getByRole('list', { name: 'Что нашлось' })).getAllByRole('button').map((b) => b.textContent);
    expect(found()).toEqual(['Оформление', 'Найти пользователя «снег»']);
    await userEvent.clear(field);
    await userEvent.type(field, 'новые главы{Enter}');
    await vi.waitFor(() => expect(router.state.location.pathname + router.state.location.search).toBe('/channel/rubrics?ch=manga&r=manga_chapters'));
    expect(screen.queryByRole('searchbox', { name: 'Поиск по админке' })).toBeNull();
  });

  it('старый адрес редакции ведёт на неделю', async () => {
    stubApi((c) => (c.path === '/v1/admin/me' ? ME : undefined));
    const router = await open('/editorial');
    await vi.waitFor(() => expect(router.state.location.pathname).toBe('/channel'));
  });
});
