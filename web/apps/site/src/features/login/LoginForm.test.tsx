import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { LoginForm } from './LoginForm';

interface Call { method: string; path: string; body: unknown; headers: Headers }

const json = (status: number, body: unknown) => (status === 204 ? new Response(null, { status }) : new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 300 ? 'application/json' : 'application/problem+json' } }));

const encode = (value: unknown) => btoa(String.fromCharCode(...new TextEncoder().encode(JSON.stringify(value))));
const FIELDS = { id: 42, first_name: 'Аня', auth_date: 1_780_000_000, hash: 'ab'.repeat(32) };

async function renderForm(hash: string, reply: (c: Call) => Response) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL, init?: RequestInit) => {
    const req = input instanceof Request ? input : new Request(input, init);
    const text = await req.clone().text();
    const call: Call = { method: req.method, path: new URL(req.url).pathname.replace('/api', ''), body: text ? JSON.parse(text) : undefined, headers: req.headers };
    calls.push(call);
    return reply(call);
  });
  window.history.replaceState(null, '', `/login.html${hash}`);
  const assign = vi.fn();
  const replace = vi.fn();
  vi.stubGlobal('location', { ...window.location, assign, replace });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient()}>
        <LoginForm />
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return { calls, assign, replace };
}

const config = (c: Call) => (c.path === '/v1/auth/telegram/config' ? json(200, { bot_id: '777', state: 's1' }) : json(204, null));

afterEach(() => {
  vi.unstubAllGlobals();
  window.sessionStorage.clear();
  document.documentElement.lang = '';
});

describe('LoginForm', () => {
  it('кнопка берёт номер бота и метку, запоминает метку и уходит в Telegram в этой же вкладке', async () => {
    const { assign } = await renderForm('', config);
    await userEvent.click(screen.getByRole('button', { name: site.login.button }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledOnce());
    const url = new URL(assign.mock.calls[0]![0] as string);
    expect(url.origin + url.pathname).toBe('https://oauth.telegram.org/auth');
    expect(url.searchParams.get('bot_id')).toBe('777');
    expect(url.searchParams.get('return_to')).toBe(`${window.location.origin}/login.html`);
    expect(window.sessionStorage.getItem('ah:tg-login-state')).toBe('s1');
  });

  it('возврат из Telegram: поля и метка уходят в API с защитным заголовком, затем открывается главная', async () => {
    window.sessionStorage.setItem('ah:tg-login-state', 's1');
    const { calls, replace } = await renderForm(`#tgAuthResult=${encode(FIELDS)}`, config);
    await vi.waitFor(() => expect(replace).toHaveBeenCalledWith('/?from=login'));
    const login = calls.find((c) => c.path === '/v1/auth/telegram/login')!;
    expect(login.method).toBe('POST');
    expect(login.body).toEqual({ state: 's1', fields: FIELDS, language: 'ru' });
    expect(login.headers.get('x-requested-with')).toBe('anime-hub');
    expect(new URL(document.URL).hash).toBe('');
    expect(window.sessionStorage.getItem('ah:tg-login-state')).toBeNull();
  });

  it('с английской страницы Telegram возвращает на английскую', async () => {
    document.documentElement.lang = 'en';
    const { assign } = await renderForm('', config);
    await userEvent.click(screen.getByRole('button', { name: site.login.button }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledOnce());
    expect(new URL(assign.mock.calls[0]![0] as string).searchParams.get('return_to')).toBe(`${window.location.origin}/login.html?lang=en`);
  });

  it('язык страницы достаётся новому аккаунту: уходит вместе со входом', async () => {
    document.documentElement.lang = 'en';
    window.sessionStorage.setItem('ah:tg-login-state', 's1');
    const { calls, replace } = await renderForm(`#tgAuthResult=${encode(FIELDS)}`, config);
    await vi.waitFor(() => expect(replace).toHaveBeenCalled());
    expect(calls.find((c) => c.path === '/v1/auth/telegram/login')?.body).toMatchObject({ language: 'en' });
  });

  it('отказ API показывает причину доступным сообщением, главная не открывается', async () => {
    const { replace } = await renderForm(`#tgAuthResult=${encode(FIELDS)}`, () => json(401, { code: 'login_rejected', title: 'x', extra: { reason: 'replay' } }));
    expect((await screen.findAllByRole('alert'))[0]?.textContent).toBe(site.login.error.replay);
    expect(replace).not.toHaveBeenCalled();
  });

  it('если API не отдал настройки — сообщение, а не пустая страница; лимит — своё сообщение', async () => {
    await renderForm('', () => json(404, {}));
    await userEvent.click(screen.getByRole('button', { name: site.login.button }));
    expect(await screen.findByText(site.login.unavailable)).toBeTruthy();
  });

  it('лимит попыток: сообщение «Слишком много попыток»', async () => {
    await renderForm('', () => json(429, { code: 'rate_limited', title: 'x' }));
    await userEvent.click(screen.getByRole('button', { name: site.login.button }));
    expect(await screen.findByText(site.login.error.rate)).toBeTruthy();
  });
});
