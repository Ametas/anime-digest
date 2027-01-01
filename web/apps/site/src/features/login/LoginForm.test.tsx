import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { LoginForm } from './LoginForm';
import { readIntent } from './model';

interface Call { method: string; path: string; body: unknown; headers: Headers }

const json = (status: number, body: unknown) => (status === 204 ? new Response(null, { status }) : new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 300 ? 'application/json' : 'application/problem+json' } }));

const encode = (value: unknown) => btoa(String.fromCharCode(...new TextEncoder().encode(JSON.stringify(value))));
const FIELDS = { id: 42, first_name: 'Аня', auth_date: 1_780_000_000, hash: 'ab'.repeat(32) };

async function renderForm(address: string, reply: (c: Call) => Response) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL, init?: RequestInit) => {
    const req = input instanceof Request ? input : new Request(input, init);
    const text = await req.clone().text();
    const call: Call = { method: req.method, path: new URL(req.url).pathname.replace('/api', ''), body: text ? JSON.parse(text) : undefined, headers: req.headers };
    calls.push(call);
    return reply(call);
  });
  window.history.replaceState(null, '', `/login.html${address}`);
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

const GOOGLE = 'https://accounts.google.com/o/oauth2/v2/auth?state=g1';
const config = (c: Call) => {
  if (c.path === '/v1/auth/telegram/config') return json(200, { bot_id: '777', state: 's1' });
  if (c.path === '/v1/auth/providers') return json(200, { items: ['google', 'discord'] });
  if (c.path.endsWith('/start')) return json(200, { url: GOOGLE });
  return json(204, null);
};

afterEach(() => {
  vi.unstubAllGlobals();
  window.sessionStorage.clear();
  document.documentElement.lang = '';
});

describe('LoginForm', () => {
  it('кнопка берёт номер бота и метку, запоминает метку и уходит в Telegram в этой же вкладке', async () => {
    const { assign } = await renderForm('', config);
    await userEvent.click(screen.getByRole('button', { name: 'Войти через Telegram' }));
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
    await userEvent.click(screen.getByRole('button', { name: 'Войти через Telegram' }));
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
    await userEvent.click(screen.getByRole('button', { name: 'Войти через Telegram' }));
    expect(await screen.findByText(site.login.unavailable)).toBeTruthy();
  });

  it('лимит попыток: сообщение «Слишком много попыток»', async () => {
    await renderForm('', () => json(429, { code: 'rate_limited', title: 'x' }));
    await userEvent.click(screen.getByRole('button', { name: 'Войти через Telegram' }));
    expect(await screen.findByText(site.login.error.rate)).toBeTruthy();
  });

  it('без ключей остаётся один Telegram, с ключами — кнопки остальных сервисов', async () => {
    await renderForm('', (c) => (c.path === '/v1/auth/providers' ? json(200, { items: [] }) : config(c)));
    await vi.waitFor(() => expect(screen.getAllByRole('button')).toHaveLength(import.meta.env.DEV ? 2 : 1));
    expect(screen.queryByRole('button', { name: 'Войти через Google' })).toBeNull();
  });

  it('Google: берёт адрес у API и уходит на него, язык страницы достаётся новому аккаунту', async () => {
    document.documentElement.lang = 'en';
    const { calls, assign } = await renderForm('', config);
    await userEvent.click(await screen.findByRole('button', { name: 'Войти через Google' }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith(GOOGLE));
    const start = calls.find((c) => c.path === '/v1/auth/oauth/google/start')!;
    expect(start.body).toEqual({ language: 'en', link: false });
    expect(start.headers.get('x-requested-with')).toBe('anime-hub');
    expect(readIntent()).toEqual({ link: false, lang: 'en' });
  });

  it('возврат из Google: код и метка уходят в API и пропадают из адреса, затем открывается главная', async () => {
    const { calls, replace } = await renderForm('?state=g1&code=c1&scope=openid', config);
    await vi.waitFor(() => expect(replace).toHaveBeenCalledWith('/?from=login'));
    expect(calls.filter((c) => c.path === '/v1/auth/oauth/finish').map((c) => c.body)).toEqual([{ state: 'g1', code: 'c1' }]);
    expect(new URL(document.URL).search).toBe('');
  });

  it('человек передумал у сервиса: говорим об этом, API не спрашиваем', async () => {
    const { calls } = await renderForm('?state=g1&error=access_denied', config);
    expect(await screen.findByText(site.login.error.denied)).toBeTruthy();
    expect(calls.some((c) => c.path === '/v1/auth/oauth/finish')).toBe(false);
  });

  it('привязка: Telegram уходит в свою ручку, при удаче открываются настройки', async () => {
    window.sessionStorage.setItem('ah:login-intent', '{"link":true,"lang":"ru"}');
    const { calls, replace } = await renderForm(`#tgAuthResult=${encode(FIELDS)}`, config);
    await vi.waitFor(() => expect(replace).toHaveBeenCalledWith('/?settings=account'));
    expect(calls.some((c) => c.path === '/v1/auth/telegram/link')).toBe(true);
    expect(calls.some((c) => c.path === '/v1/auth/telegram/login')).toBe(false);
  });

  it('привязка не удалась: причина и возврат в настройки вместо кнопок входа', async () => {
    window.sessionStorage.setItem('ah:login-intent', '{"link":true,"lang":"ru"}');
    const { assign } = await renderForm('?state=g1&code=c1', (c) => (c.path === '/v1/auth/oauth/finish' ? json(401, { code: 'login_rejected', title: 'x', extra: { reason: 'taken' } }) : config(c)));
    expect(await screen.findByText(site.login.error.taken)).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Войти через Google' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: site.login.back }));
    expect(assign).toHaveBeenCalledWith('/?settings=account');
  });

  describe('у человека уже есть второй аккаунт', () => {
    const PREVIEW = { keep: { name: 'Аня', logins: ['telegram'], entries: 120 }, join: { name: 'Anna', logins: ['google'], entries: 1 }, shared: 2 };
    const link = (confirmed: (c: Call) => Response) => {
      window.sessionStorage.setItem('ah:login-intent', JSON.stringify({ link: true, lang: 'ru' }));
      return renderForm('?state=g1&code=c1', (c) => {
        if (c.path === '/v1/auth/oauth/finish') return json(401, { code: 'login_rejected', status: 401, extra: { reason: 'merge' } });
        if (c.path === '/v1/auth/merge') return c.method === 'GET' ? json(200, PREVIEW) : confirmed(c);
        return config(c);
      });
    };

    it('показывает, что сольётся, и объединяет только после подтверждения', async () => {
      const { calls, replace } = await link(() => json(204, null));
      expect(await screen.findByText('Аня, вход через Telegram')).toBeInTheDocument();
      expect(screen.getByText('120 тайтлов в дневнике')).toBeInTheDocument();
      expect(screen.getByText(/2 тайтла есть в обоих дневниках/)).toBeInTheDocument();
      expect(calls.some((c) => c.path === '/v1/auth/merge' && c.method === 'POST')).toBe(false);
      await userEvent.click(screen.getByRole('button', { name: 'Объединить' }));
      await vi.waitFor(() => expect(replace).toHaveBeenCalledWith('/?settings=account'));
      expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/auth/merge')!.headers.get('x-requested-with')).toBe('anime-hub');
    });

    it('отказ оставляет оба аккаунта и возвращает в настройки', async () => {
      const { calls, replace } = await link(() => json(204, null));
      await userEvent.click(await screen.findByRole('button', { name: 'Не объединять' }));
      expect(replace).toHaveBeenCalledWith('/?settings=account');
      expect(calls.some((c) => c.path === '/v1/auth/merge' && c.method === 'POST')).toBe(false);
    });

    it('слить нельзя: причина словами', async () => {
      await link(() => json(401, { code: 'login_rejected', status: 401, extra: { reason: 'busy' } }));
      await userEvent.click(await screen.findByRole('button', { name: 'Объединить' }));
      expect(await screen.findByRole('alert')).toHaveTextContent('ещё идёт импорт');
      expect(screen.queryByRole('button', { name: 'Объединить' })).toBeNull();
    });
  });
});
