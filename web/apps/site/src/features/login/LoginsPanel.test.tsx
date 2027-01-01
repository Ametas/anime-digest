import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { LoginsPanel } from './LoginsPanel';

const login = (provider: string, removable: boolean, username: string | null = null) => ({ provider, username, linked_at: '2027-01-01T00:00:00Z', removable });
const TELEGRAM = login('telegram', false, 'anya');

async function renderPanel(mine: unknown[], offered: string[]) {
  const calls: { method: string; path: string; body: string }[] = [];
  const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    calls.push({ method: req.method, path, body: await req.clone().text() });
    if (path === '/v1/me/logins') return ok(mine);
    if (path === '/v1/auth/providers') return ok({ items: offered });
    if (path === '/v1/auth/telegram/config') return ok({ bot_id: '777', state: 's1' });
    if (path === '/v1/auth/oauth/google/start') return ok({ url: 'https://accounts.google.com/x' });
    return ok([TELEGRAM]);
  });
  const assign = vi.fn();
  vi.stubGlobal('location', { ...window.location, assign });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <LoginsPanel />
      </QueryClientProvider>
    </I18nextProvider>,
  );
  await vi.waitFor(() => expect(calls).toHaveLength(2));
  return { calls, assign };
}

afterEach(() => { vi.unstubAllGlobals(); window.sessionStorage.clear(); });

describe('LoginsPanel', () => {
  it('выбирать не из чего — раздела нет', async () => {
    await renderPanel([TELEGRAM], []);
    expect(screen.queryByRole('heading')).toBeNull();
  });

  it('привязывает Google к этому аккаунту', async () => {
    const { calls, assign } = await renderPanel([TELEGRAM], ['google']);
    expect(await screen.findByText('Привязан: anya')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Отвязать Telegram' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Привязать Google' }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('https://accounts.google.com/x'));
    expect(JSON.parse(calls.find((c) => c.path.endsWith('/start'))!.body)).toMatchObject({ link: true });
  });

  it('вошедшему через Google объясняет, зачем Telegram, и ведёт его привязать', async () => {
    const { assign } = await renderPanel([login('google', false, 'Anna')], ['google']);
    expect(await screen.findByText(site.settings.logins.telegramNone)).toBeTruthy();
    await userEvent.click(screen.getByRole('button', { name: 'Привязать Telegram' }));
    await vi.waitFor(() => expect(assign.mock.calls[0]?.[0]).toMatch(/^https:\/\/oauth\.telegram\.org\/auth/));
  });

  it('отвязывает: строка меняется по ответу API; привязанное видно, даже если сервис выключили', async () => {
    const { calls } = await renderPanel([TELEGRAM, login('discord', true, 'anya_d')], ['google']);
    await userEvent.click(await screen.findByRole('button', { name: 'Отвязать Discord' }));
    await vi.waitFor(() => expect(screen.queryByText('Привязан: anya_d')).toBeNull());
    expect(calls.some((c) => c.method === 'DELETE' && c.path === '/v1/me/logins/discord')).toBe(true);
  });
});
