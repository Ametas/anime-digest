import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../locales/ru/site.json';
import { routes } from './routes';

const profile = { user_id: 1, display_name: 'Тест', language: 'ru', timezone: 'UTC', status: 'active', referral_code: 'r', created_at: '2026-01-01T00:00:00Z', settings: {} };
const json = (status: number, body: unknown) =>
  Promise.resolve(new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json' } }));

async function renderAt(path: string, fetchImpl: typeof fetch = () => json(200, profile)) {
  vi.stubGlobal('fetch', fetchImpl);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient()}>
        <UiProvider><RouterProvider router={router} /></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return router;
}

afterEach(() => vi.unstubAllGlobals());

describe('маршруты сайта', () => {
  it('главная открывается лениво, заголовок из переводов', async () => {
    await renderAt('/');
    expect(await screen.findByRole('heading', { level: 1, name: 'Главная' })).toBeInTheDocument();
  });

  it('экраны-заглушки показывают своё название', async () => {
    await renderAt('/schedule');
    expect(await screen.findByRole('heading', { level: 1, name: 'Расписание' })).toBeInTheDocument();
  });

  it('неизвестный адрес ведёт на главную', async () => {
    const router = await renderAt('/нет-такого');
    expect(await screen.findByRole('heading', { level: 1, name: 'Главная' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
  });
});

describe('вход и выход', () => {
  it('в настройках имя из профиля и кнопка выхода', async () => {
    await renderAt('/settings');
    expect(await screen.findByText('Вы вошли как Тест')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Выйти' })).toBeInTheDocument();
  });

  it('капсула навигации: разделы по подписям, текущий отмечен', async () => {
    await renderAt('/schedule');
    const nav = await screen.findByRole('navigation', { name: 'Разделы' });
    expect(nav).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Расписание' })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByRole('link', { name: 'Дневник' })).not.toHaveAttribute('aria-current');
    expect(screen.getByRole('link', { name: 'Тариф' })).toHaveAttribute('href', '/pro');
  });

  it('без сессии (401) ведёт на страницу входа и не показывает экран', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    await renderAt('/schedule', () => json(401, { title: 'Unauthorized', status: 401 }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/login.html'));
    expect(screen.queryByRole('heading', { level: 1, name: 'Расписание' })).toBeNull();
  });

  it('сбой API (не 401) — сообщение, а не редирект', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    await renderAt('/', () => json(500, { title: 'boom', status: 500 }));
    expect(await screen.findByRole('alert', {}, { timeout: 5000 })).toHaveTextContent('Не удалось загрузить профиль');
    expect(assign).not.toHaveBeenCalled();
  });

  it('выход отправляет POST с защитным заголовком и уходит на страницу входа', async () => {
    const assign = vi.fn();
    vi.stubGlobal('location', { ...window.location, assign, origin: window.location.origin });
    const calls: Request[] = [];
    await renderAt('/settings', (input) => {
      const req = input as Request;
      calls.push(req);
      return req.url.endsWith('/v1/auth/logout') ? Promise.resolve(new Response(null, { status: 204 })) : json(200, profile);
    });
    (await screen.findByRole('button', { name: 'Выйти' })).click();
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/login.html'));
    const logout = calls.find((c) => c.url.endsWith('/v1/auth/logout'));
    expect(logout?.method).toBe('POST');
    expect(logout?.headers.get('x-requested-with')).toBe('anime-hub');
  });
});
