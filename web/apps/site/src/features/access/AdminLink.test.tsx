import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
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
  const assign = vi.fn();
  vi.stubGlobal('location', { ...window.location, assign });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <MemoryRouter><AdminLink className="link" /></MemoryRouter>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return { calls, assign };
}

afterEach(() => vi.unstubAllGlobals());

describe('пункт «Админка» в боковой панели', () => {
  it('не администратору (404) пункта нет', async () => {
    const { calls } = await mount(() => reply(404, { code: 'not_found', title: 'x' }));
    await vi.waitFor(() => expect(calls.length).toBe(1));
    expect(screen.queryByRole('link', { name: 'Админка' })).toBeNull();
  });

  it('при открытой админской сессии — обычная ссылка на /admin/, сессию не трогает', async () => {
    const { calls } = await mount(() => reply(200, { passkeys: 0, elevated: true }));
    const link = await screen.findByRole('link', { name: 'Админка' });
    expect(link).toHaveAttribute('href', '/admin/');
    await userEvent.click(link);
    expect(calls.some((c) => c.path === '/v1/auth/access/session')).toBe(false);
  });

  it('без открытой сессии один клик подтверждает её и ведёт в админку', async () => {
    const { calls, assign } = await mount((c) => (c.path === '/v1/auth/access/status' ? reply(200, { passkeys: 1, elevated: false }) : reply(204)));
    await userEvent.click(await screen.findByRole('link', { name: 'Админка' }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/admin/'));
    expect(calls.find((c) => c.path === '/v1/auth/access/session')?.method).toBe('POST');
  });
});
