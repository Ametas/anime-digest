import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { AccountPanel } from './AccountPanel';

const reply = (status: number, body?: unknown) =>
  status === 204 ? new Response(null, { status }) : new Response(JSON.stringify(body ?? {}), { status, headers: { 'content-type': status < 300 ? 'application/json' : 'application/problem+json' } });

async function renderRow(logoutAll: number) {
  const posts: Request[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    if (path === '/v1/me') return reply(200, { user_id: 1, display_name: 'Тест', language: 'ru', timezone: 'UTC', status: 'active', referral_code: 'r', created_at: '2026-01-01T00:00:00Z', settings: {} });
    if (path === '/v1/auth/logout-all') {
      posts.push(req);
      return reply(logoutAll, { code: 'internal', title: 'x' });
    }
    return reply(404, { code: 'not_found', title: 'x' });
  });
  const assign = vi.fn();
  vi.stubGlobal('location', { ...window.location, assign });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <AccountPanel />
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return { posts, assign };
}

afterEach(() => vi.unstubAllGlobals());

describe('AccountPanel: выйти на всех устройствах', () => {
  it('POST с защитным заголовком, затем страница входа', async () => {
    const { posts, assign } = await renderRow(204);
    await userEvent.click(screen.getByRole('button', { name: site.session.logoutAll.button }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/login.html'));
    expect(posts).toHaveLength(1);
    expect(posts[0]!.method).toBe('POST');
    expect(posts[0]!.headers.get('x-requested-with')).toBe('anime-hub');
  });

  it('сбой — сообщение, на странице остаёмся', async () => {
    const { assign } = await renderRow(500);
    await userEvent.click(screen.getByRole('button', { name: site.session.logoutAll.button }));
    expect(await screen.findByRole('alert')).toHaveTextContent(site.session.logoutAll.error);
    expect(assign).not.toHaveBeenCalled();
  });
});
