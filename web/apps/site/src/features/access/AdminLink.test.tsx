import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, Route, Routes } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { AdminHost } from './AdminHost';
import { AdminLink } from './AdminLink';

interface Call { method: string; path: string }

const reply = (status: number, body?: unknown) =>
  status === 204 ? new Response(null, { status }) : new Response(JSON.stringify(body ?? {}), { status, headers: { 'content-type': status < 300 ? 'application/json' : 'application/problem+json' } });

async function mount(answer: (c: Call) => Response) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL, init?: RequestInit) => {
    const req = input instanceof Request ? input : new Request(input, init);
    const call = { method: req.method, path: new URL(req.url).pathname.replace('/api', '') };
    calls.push(call);
    return answer(call);
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <MemoryRouter initialEntries={['/admin']}>
          <AdminLink className="link" />
          <Routes>
            <Route path="/admin/*" element={<AdminHost />} />
            <Route path="/" element={<p>Главная</p>} />
          </Routes>
        </MemoryRouter>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return { calls };
}

const mountAdmin = vi.fn();
const unmount = vi.fn();
vi.mock('/admin/embed.js', () => ({ mountAdmin: (container: HTMLElement) => { mountAdmin(container); return Promise.resolve({ unmount }); } }));

afterEach(() => { vi.unstubAllGlobals(); mountAdmin.mockClear(); unmount.mockClear(); });

describe('пункт «Админка» в боковой панели и экран админки в оболочке', () => {
  it('не администратору (404): пункта нет, экран уводит на главную, код админки не грузится', async () => {
    const { calls } = await mount(() => reply(404, { code: 'not_found', title: 'x' }));
    expect(await screen.findByText('Главная')).toBeTruthy();
    expect(screen.queryByRole('link', { name: 'Админка' })).toBeNull();
    expect(calls.some((c) => c.path === '/v1/auth/access/session')).toBe(false);
    expect(mountAdmin).not.toHaveBeenCalled();
  });

  it('при открытой админской сессии админка монтируется сразу, без повторного подтверждения и без перехода на другую страницу', async () => {
    const { calls } = await mount(() => reply(200, { passkeys: 0, elevated: true }));
    expect(await screen.findByRole('link', { name: 'Админка' })).toHaveAttribute('href', '/admin');
    await vi.waitFor(() => expect(mountAdmin).toHaveBeenCalledTimes(1));
    expect(calls.some((c) => c.path === '/v1/auth/access/session')).toBe(false);
  });

  it('без открытой сессии сначала подтверждает её (POST), потом монтирует админку', async () => {
    const { calls } = await mount((c) => (c.path === '/v1/auth/access/status' ? reply(200, { passkeys: 1, elevated: false }) : reply(204)));
    await vi.waitFor(() => expect(mountAdmin).toHaveBeenCalledTimes(1));
    expect(calls.find((c) => c.path === '/v1/auth/access/session')?.method).toBe('POST');
  });

  it('уход с экрана снимает админку', async () => {
    await mount(() => reply(200, { passkeys: 0, elevated: true }));
    await vi.waitFor(() => expect(mountAdmin).toHaveBeenCalledTimes(1));
    cleanup();
    expect(unmount).toHaveBeenCalledTimes(1);
  });

  it('отказ подтверждения: сообщение и кнопка открыть отдельной страницей, админка не монтируется', async () => {
    await mount((c) => (c.path === '/v1/auth/access/status' ? reply(200, { passkeys: 0, elevated: false }) : reply(500, { code: 'x', title: 'x' })));
    expect(await screen.findByRole('button', { name: 'Открыть админку' })).toBeTruthy();
    expect(mountAdmin).not.toHaveBeenCalled();
  });
});
