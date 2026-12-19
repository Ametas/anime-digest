import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { AccountRow } from './AccountRow';

const ID = 'abcdefghijklmnopqrstuvwx';
const reply = (status: number, body?: unknown) =>
  status === 204 ? new Response(null, { status }) : new Response(JSON.stringify(body ?? {}), { status, headers: { 'content-type': status < 300 ? 'application/json' : 'application/problem+json' } });

async function renderRow(decision: () => string) {
  const posts: (string | null)[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    if (path === '/v1/me') return reply(200, { user_id: 1, display_name: 'Тест', language: 'ru', timezone: 'UTC', status: 'active', referral_code: 'r', created_at: '2026-01-01T00:00:00Z', settings: {} });
    if (path === '/v1/auth/logout-all') {
      posts.push(req.headers.get('x-confirmation'));
      return req.headers.get('x-confirmation') === ID
        ? reply(204)
        : reply(428, { code: 'confirmation_required', title: 'x', extra: { id: ID, bot_url: `https://t.me/hub_bot?start=cf_${ID}`, expires_in: 300 } });
    }
    if (path === `/v1/me/confirmations/${ID}`) return reply(200, { id: ID, action: 'logout_all', decision: decision(), ip: '', device: '', created_at: '2026-12-19T00:00:00Z', expires_in: 290 });
    return reply(404, { code: 'not_found', title: 'x' });
  });
  const assign = vi.fn();
  vi.stubGlobal('location', { ...window.location, assign });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <AccountRow />
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return { posts, assign };
}

afterEach(() => vi.unstubAllGlobals());

describe('AccountRow: выйти на всех устройствах', () => {
  it('ждёт «Подтвердить» в боте, повторяет запрос с кодом и уходит на страницу входа', async () => {
    let decision = 'pending';
    const { posts, assign } = await renderRow(() => decision);
    await userEvent.click(screen.getByRole('button', { name: site.session.logoutAll.button }));
    expect(await screen.findByRole('link', { name: site.session.confirm.openBot })).toHaveAttribute('href', `https://t.me/hub_bot?start=cf_${ID}`);
    expect(assign).not.toHaveBeenCalled();
    decision = 'approved';
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/login.html'), { timeout: 4000 });
    expect(posts).toEqual([null, ID]);
  });

  it('отказ в боте — сессии остаются, понятная ошибка', async () => {
    const { posts, assign } = await renderRow(() => 'denied');
    await userEvent.click(screen.getByRole('button', { name: site.session.logoutAll.button }));
    expect(await screen.findByRole('alert')).toHaveTextContent(site.session.logoutAll.error.denied);
    expect(assign).not.toHaveBeenCalled();
    expect(posts).toEqual([null]);
  });
});
